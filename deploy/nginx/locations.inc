# What the public can reach. Everything else stays inside the network.

# Docker's own resolver, asked again after a container has moved.
resolver 127.0.0.11 valid=10s;
set $web http://web:3000;
set $api http://api:8000;
set $keycloak http://keycloak:8080;
set $grafana http://grafana:3000;

server_tokens off;
client_max_body_size 1m;

proxy_http_version 1.1;
proxy_set_header Host $http_host;
proxy_set_header X-Real-IP $remote_addr;
proxy_set_header X-Forwarded-For $remote_addr;
proxy_set_header X-Forwarded-Proto $scheme;
proxy_set_header X-Forwarded-Host $http_host;
proxy_set_header X-Forwarded-Port $forwarded_port;
proxy_set_header Connection "";

location / {
    limit_req zone=pages burst=80 nodelay;
    proxy_pass $web;
}

location /assets/ {
    proxy_pass $web;
}

# Tarballs are passed on while they arrive, and imports can take a while.
location ~ ^/(admin|api/v1/admin)(/|$) {
    client_max_body_size 0;
    proxy_request_buffering off;
    proxy_read_timeout 15m;
    proxy_send_timeout 15m;
    set $target $web;
    if ($uri ~ ^/api/) { set $target $api; }
    proxy_pass $target;
}

location /api/ {
    limit_req zone=pages burst=80 nodelay;
    proxy_pass $api;
}

location /api/v1/media/ {
    proxy_cache media;
    proxy_cache_valid 200 30d;
    # Large films go straight through, so that seeking stays instant.
    proxy_cache_bypass $http_range;
    proxy_no_cache $http_range;
    proxy_pass $api;
}

location = /login {
    limit_req zone=logins burst=10 nodelay;
    proxy_pass $web;
}

# Only the parts of Keycloak that signing in needs, not its console.
location ~ ^/auth/(realms/blog|resources)/ {
    limit_req zone=logins burst=40 nodelay;
    proxy_buffer_size 16k;
    proxy_buffers 8 16k;
    proxy_pass $keycloak;
}

location /auth/ { return 404; }

location /grafana/ {
    proxy_set_header Upgrade $http_upgrade;
    proxy_set_header Connection $connection_upgrade;
    proxy_set_header Host $http_host;
    proxy_set_header X-Forwarded-Proto $scheme;
    proxy_set_header X-Real-IP $remote_addr;
    proxy_pass $grafana;
}
