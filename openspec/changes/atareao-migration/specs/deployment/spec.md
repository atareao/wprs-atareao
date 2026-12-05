# Spec: Despliegue y Migración Producción

## Module
`deploy/`, `Dockerfile`, `wprs.toml`, scripts de migración

## Contracts

### Docker Multi-Stage Build
```dockerfile
# Dockerfile (basado en wprs Dockerfile, extendido)
FROM rust:1.78-bookworm AS builder
WORKDIR /app
# Cache dependencies
COPY Cargo.toml Cargo.lock ./
COPY crates/ ./crates/
COPY wp-content/plugins/atareao-functionality/ ./wp-content/plugins/atareao-functionality/
COPY wp-content/themes/atareao-theme/ ./wp-content/themes/atareao-theme/
RUN cargo build --release --locked -p wprs --bin wprs

FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates libssl3 libpq5 sqlite3 \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/wprs /usr/local/bin/wprs
COPY --from=builder /app/wp-content /var/www/wp-content
COPY deploy/wprs.toml.prod.example /etc/wprs/wprs.toml
EXPOSE 8080
USER 1000:1000
CMD ["wprs", "serve", "--config", "/etc/wprs/wprs.toml", "--listen", "0.0.0.0:8080"]
```

### wprs.toml Production Config
```toml
# /etc/wprs/wprs.toml
[database]
# PostgreSQL en producción
type = "postgres"
url = "postgresql://wprs:${DB_PASSWORD}@db:5432/wprs"
# SQLite para dev (comentado en prod)
# type = "sqlite"
# path = "/var/lib/wprs/wprs.db"

[server]
listen = "0.0.0.0:8080"
compression = true
bundle_admin_scripts = true
trusted_proxies = ["10.0.0.0/8", "172.16.0.0/12"]  # Docker network

[cache]
shared = true
page_cache = true
object_cache = true
# Redis/Valkey opcional para multi-node
# redis_url = "redis://valkey:6379"

[media]
# Local storage (bind mount /var/www/wp-content/uploads)
type = "local"
path = "/var/www/wp-content/uploads"
# S3/R2 para producción futura:
# type = "s3"
# bucket = "wprs-media"
# region = "auto"
# endpoint = "https://xxxx.r2.cloudflarestorage.com"

[themes]
installed = ["atareao-theme"]
default = "atareao-theme"

[plugins]
installed = ["atareao-functionality", "wprs-cf", "wprs-security"]
active = ["atareao-functionality", "wprs-cf", "wprs-security"]

[security]
# wprs-security plugin config via admin
```

### Systemd Service (VPS directo)
```ini
# /etc/systemd/system/wprs-atareao.service
[Unit]
Description=WPRS Atareao CMS
After=network.target postgresql.service
Wants=postgresql.service

[Service]
Type=notify
User=wprs
Group=wprs
WorkingDirectory=/var/www/wprs
EnvironmentFile=/etc/wprs/wprs.env
ExecStart=/usr/local/bin/wprs serve --config /etc/wprs/wprs.toml
Restart=always
RestartSec=5
LimitNOFILE=65536
# Hardening
NoNewPrivileges=yes
PrivateTmp=yes
ProtectSystem=strict
ReadWritePaths=/var/www/wp-content/uploads /var/lib/wprs

[Install]
WantedBy=multi-user.target
```

### PostgreSQL Init Script
```sql
-- /docker-entrypoint-initdb.d/01-wprs.sql
CREATE USER wprs WITH ENCRYPTED PASSWORD '${DB_PASSWORD}';
CREATE DATABASE wprs OWNER wprs;
GRANT ALL PRIVILEGES ON DATABASE wprs TO wprs;
-- Extensiones necesarias
\c wprs
CREATE EXTENSION IF NOT EXISTS "uuid-ossp";
CREATE EXTENSION IF NOT EXISTS "pg_trgm";  -- búsqueda trigram
```

### WXR Migration Script
```bash
#!/bin/bash
# scripts/migrate-wxr.sh
set -euo pipefail

WP_SOURCE="https://atareao.es"
WXR_FILE="/tmp/atareao-export-$(date +%Y%m%d).xml"
WPRS_CLI="wprs wp --config /etc/wprs/wprs.toml"

echo "1. Exportando WXR desde WordPress PHP..."
ssh user@php-server "wp export --dir=/tmp --with_attachments --post_type=post,page,tutorial,capitulo,aplicacion,podcast,software" 
scp user@php-server:/tmp/atareao-export-*.xml "$WXR_FILE"

echo "2. Importando a wprs (SQLite local para test)..."
$WPRS_CLI import "$WXR_FILE" --authors=create --skip=attachments

echo "3. Verificando conteos..."
$WPRS_CLI eval "
    global \$wpdb;
    foreach (['post','page','tutorial','capitulo','aplicacion','podcast','software'] as \$pt) {
        \$count = \$wpdb->get_var(\"SELECT COUNT(*) FROM \$wpdb->posts WHERE post_type='\$pt'\");
        echo \"\$pt: \$count\n\";
    }
"

echo "4. Migrando media (opcional: rsync uploads)..."
rsync -avz user@php-server:/var/www/html/wp-content/uploads/ /var/www/wp-content/uploads/

echo "5. Regenerando rewrite rules..."
$WPRS_CLI rewrite flush --hard

echo "Migración completa. Verificar en http://localhost:8080"
```

### Health Checks
```rust
// En plugin admin_pages.rs - endpoint /wp-json/atareao/v1/tools/health
pub fn health_check<C: AtareaoContext>(cx: &mut C) -> HealthResponse {
    let db_ok = cx.query_row("SELECT 1").is_ok();
    let cache_ok = true; // wprs in-memory siempre OK
    let disk_ok = check_disk_space("/var/www/wp-content/uploads", 1_000_000_000); // 1GB libre
    
    HealthResponse {
        status: if db_ok && disk_ok { "healthy" } else { "degraded" },
        checks: serde_json::json!({
            "database": db_ok,
            "cache": cache_ok,
            "disk": disk_ok,
            "version": env!("CARGO_PKG_VERSION")
        }),
        timestamp: chrono::Utc::now().to_rfc3339(),
    }
}
```

### Backup Strategy
```bash
#!/bin/bash
# scripts/backup.sh (cron daily 03:00)
set -euo pipefall

BACKUP_DIR="/backups/wprs"
DATE=$(date +%Y%m%d_%H%M%S)

# 1. PostgreSQL dump
pg_dump -h db -U wprs wprs | zstd -19 > "$BACKUP_DIR/wprs-db-$DATE.sql.zst"

# 2. Media files (incremental rsync a storage remoto)
rsync -avz --delete /var/www/wp-content/uploads/ s3://wprs-backups/media/

# 3. Config
cp /etc/wprs/wprs.toml "$BACKUP_DIR/wprs-config-$DATE.toml"

# 4. Retención: 30 días local, 1 año remoto
find "$BACKUP_DIR" -name "*.zst" -mtime +30 -delete
```

### CI/CD GitHub Actions
```yaml
# .github/workflows/deploy.yml
name: Deploy wprs-atareao
on:
  push:
    branches: [main]
  workflow_dispatch:

jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - name: Build release
        run: cargo build --release --locked -p wprs --bin wprs
      - name: Run tests
        run: cargo test --locked
      - name: Clippy
        run: cargo clippy -- -D warnings
      - name: Build Docker image
        run: |
          docker build -t ghcr.io/TU-ORG/wprs-atareao:${{ github.sha }} .
          docker push ghcr.io/TU-ORG/wprs-atareao:${{ github.sha }}
  
  deploy-staging:
    needs: build
    runs-on: ubuntu-latest
    environment: staging
    steps:
      - name: Deploy to staging VPS
        run: |
          ssh staging "docker pull ghcr.io/TU-ORG/wprs-atareao:${{ github.sha }} && \
            docker compose -f /opt/wprs/staging.docker-compose.yml up -d"
      - name: Smoke tests
        run: |
          sleep 10
          curl -f https://staging.atareao.es/wp-json/atareao/v1/tools/health
  
  deploy-prod:
    needs: deploy-staging
    runs-on: ubuntu-latest
    environment: production
    steps:
      - name: Deploy to production
        run: |
          ssh prod "docker pull ghcr.io/TU-ORG/wprs-atareao:${{ github.sha }} && \
            docker compose -f /opt/wprs/prod.docker-compose.yml up -d"
```

## Scenarios (BDD)

### Scenario 1: Docker build produce imagen < 100MB
**When** `docker build -t wprs-atareao .`
**Then** imagen final < 100MB
**And** `docker run --rm wprs-atareao wprs --version` muestra versión correcta

### Scenario 2: Cold start < 3 segundos
**When** `docker run -d --name test wprs-atareao`
**And** wait for HTTP 200 en `/wp-json/atareao/v1/tools/health`
**Then** tiempo transcurrido < 3s

### Scenario 3: WXR import zero data loss
**Given** export WXR de producción (1000+ posts, 5 CPTs, media)
**When** import script ejecuta en wprs local
**Then** conteos por post_type coinciden ±0
**And** meta fields custom (podcast_guid, SEO, etc.) preservados
**And** rewrites funcionan (capítulos, podcasts)

### Scenario 4: PostgreSQL connection pooling
**Given** 100 concurrent requests
**When** load test 30s
**Then** 0 connection errors
**And** p99 latency < 200ms

### Scenario 5: Cache invalidation en write
**Given** página cacheada en HTTP cache
**When** usuario edita y publica post
**Then** subsequent GET muestra contenido actualizado (no stale)
**And** `X-Cache-Status: MISS` en primera request tras publish

### Scenario 6: Health endpoint reporta estado real
**When** DB caído
**Then** `GET /wp-json/atareao/v1/tools/health` → `{"status":"degraded","checks":{"database":false}}`
**When** DB recuperado
**Then** `{"status":"healthy","checks":{"database":true}}`

### Scenario 7: Rollback Docker < 30s
**Given** deploy malo en prod
**When** `docker compose -f prod.docker-compose.yml up -d --force-recreate` con tag anterior
**Then** servicio restaurado < 30s
**And** 0 data loss (DB separada)

## Non-Goals
- No Kubernetes (single VPS + Docker Compose)
- No CDN config (Cloudflare/CloudFront aparte)
- No monitoring stack (Prometheus/Grafana futuro)
- No multi-region (single VPS)
