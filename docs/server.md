# chaoz-server - the server of chaoz behind a reverse proxy

## BLUF

`chaoz-server` is the server of chaoz for sync, sharing, and AI agents.
The base works: TLS listeners for HTTP/1.1, HTTP/2, and HTTP/3 on port 8443 with a self-signed certificate.
The data directory is encrypted, and the server has a rate limit and an audit log.
Accounts, sync, sharing, and MCP endpoints do not exist yet.
Put the server behind a reverse proxy that has the public certificate, and give the proxy the certificate of the server.

## Usage

    chaoz-server [--config FILE] [serve]
    chaoz-server key new
    chaoz-server [--config FILE] key rotate --new-key-file FILE
    chaoz-server [--config FILE] cert show
    chaoz-server [--config FILE] cert new
    chaoz-server [--config FILE] backup DIR
    chaoz-server [--config FILE] audit [--limit N]

`serve` runs the server and is the default.
`key new` prints a new master key.
`key rotate` encrypts the data with the key of a new file.
`cert show` prints the path and the SHA-256 fingerprint of the certificate.
`cert new` makes a new self-signed certificate.
`backup` writes a copy of the data to an empty directory.
`audit` prints the newest entries of the audit log, 50 by default.

## Description

The server expects a reverse proxy, for example Traefik (ADR-027).
The proxy has the public address on ports 80 and 443 and gets the public certificate through ACME.
The server has no ACME.

The server listens on one port number: TCP for HTTP/1.1 and HTTP/2, and UDP for HTTP/3.
All listeners use TLS, with TLS 1.2 as the minimum for TCP.
At the first start the server makes a key and a self-signed certificate with a lifetime of 10 years.
It writes the certificate to `tls/cert.pem` in the data directory and prints the fingerprint.
Give this file to the proxy as the only root for the connection to the server.
Then the traffic between the proxy and the server is encrypted, and the proxy accepts no other server.

A client gets HTTP/3 from the proxy.
Traefik speaks HTTP/1.1 or HTTP/2 to the server.
The HTTP/3 listener of the server answers direct connections, for example in a private network.

The server finds the address of each client for the rate limit and the audit log.
If a request comes from a trusted proxy, the server reads the `Forwarded` header, or else the `X-Forwarded-For` header.
It takes the last address in the header that is not a trusted proxy.
If a request comes from any other address, the headers have no effect.
By default no proxy is trusted.

The data directory holds the database, the attachments, and the certificate.
SQLCipher encrypts the database as a whole, with the audit log in it.
Each attachment is a file that is sealed with a key of its own.
The key of the certificate is a sealed file.
The master key opens all of them, and it must come from outside the data directory.
A copy of the data directory shows no content without the master key.

The routes of the base are:

| Route | Answer |
|---|---|
| `GET /healthz` | `{"status":"ok"}`, with no rate limit |
| `GET /v1/info` | The name, the version, the public address, the HTTP version, and the client address as the server sees it |
| `GET /v1/live` | The live channel as a WebSocket: a hello message, then a ping at each heartbeat |
| `GET /v1/live/events` | The live channel as server-sent events: a hello event, then a comment at each heartbeat |

## Configuration

The server reads a TOML file, then the environment.
The environment wins.
`--config` or `CHAOZ_SERVER_CONFIG` gives the path of the file.

| Key in the file | Variable | Default | Meaning |
|---|---|---|---|
| `listen` | `CHAOZ_SERVER_LISTEN` | `0.0.0.0:8443` | The address of the TCP and the UDP listener |
| `data_dir` | `CHAOZ_SERVER_DATA_DIR` | `data` | The data directory |
| `public_url` | `CHAOZ_SERVER_PUBLIC_URL` | `https://localhost:8443` | The address that clients use, at the proxy |
| `trusted_proxies` | `CHAOZ_SERVER_TRUSTED_PROXIES` | empty | The addresses or networks of the proxies, with commas in the variable |
| `master_key_file` | `CHAOZ_SERVER_MASTER_KEY_FILE` | none | The file with the master key: 64 hexadecimal characters |
| none | `CHAOZ_SERVER_MASTER_KEY` | none | The master key itself. It wins over the file |
| `cert_names` | `CHAOZ_SERVER_CERT_NAMES` | `chaoz-server`, `localhost` | The names in the self-signed certificate |
| `cert_file`, `key_file` | `CHAOZ_SERVER_CERT_FILE`, `CHAOZ_SERVER_KEY_FILE` | none | A certificate and a key in PEM form, in place of the self-signed one |
| `limits.body_bytes` | `CHAOZ_SERVER_BODY_BYTES` | 33554432 | The largest request body |
| `limits.requests_per_minute` | `CHAOZ_SERVER_REQUESTS_PER_MINUTE` | 600 | The requests of one client address in one minute. 0 is no limit |
| `live_heartbeat_seconds` | none | 15 | The seconds between two signs of life on the live channel |

The server refuses to start with no master key, and with a master key file in the data directory.

## Examples

### Deploy with Traefik and Docker Compose

The example uses the hostname `chaoz.cyberdyne.example`.
The test `server/tests/traefik.rs` runs the part between Traefik 3.6 and the server.
It covers the root certificate, the server name, a request, the WebSocket, and a long answer.
The test does not cover the ACME lines and the HTTP/3 lines of the public side.

1. Build the image from the root of the repository.

       docker build -f server/Dockerfile -t chaoz-server .

2. Make the master key. The server runs as user 65532.

       docker run --rm chaoz-server key new > master.key
       chmod 400 master.key
       sudo chown 65532 master.key

3. Write `compose.yml`.

       services:
         chaoz:
           image: chaoz-server
           restart: unless-stopped
           environment:
             CHAOZ_SERVER_PUBLIC_URL: https://chaoz.cyberdyne.example
             CHAOZ_SERVER_MASTER_KEY_FILE: /run/secrets/master_key
             CHAOZ_SERVER_TRUSTED_PROXIES: 172.30.0.2
           secrets:
             - master_key
           volumes:
             - chaoz-data:/data
           networks:
             chaoz:
               ipv4_address: 172.30.0.3

         traefik:
           image: traefik:v3.6
           restart: unless-stopped
           command:
             - --entrypoints.web.address=:80
             - --entrypoints.web.http.redirections.entrypoint.to=websecure
             - --entrypoints.websecure.address=:443
             - --entrypoints.websecure.http3=true
             - --certificatesresolvers.le.acme.email=operator@cyberdyne.example
             - --certificatesresolvers.le.acme.storage=/acme/acme.json
             - --certificatesresolvers.le.acme.tlschallenge=true
             - --providers.file.filename=/etc/traefik/dynamic.yml
           ports:
             - "80:80"
             - "443:443/tcp"
             - "443:443/udp"
           volumes:
             - ./dynamic.yml:/etc/traefik/dynamic.yml:ro
             - ./chaoz-cert.pem:/etc/traefik/chaoz-cert.pem:ro
             - acme:/acme
           networks:
             chaoz:
               ipv4_address: 172.30.0.2

       secrets:
         master_key:
           file: ./master.key

       volumes:
         chaoz-data:
         acme:

       networks:
         chaoz:
           ipam:
             config:
               - subnet: 172.30.0.0/24

4. Write `dynamic.yml`.

       http:
         routers:
           chaoz:
             rule: "Host(`chaoz.cyberdyne.example`)"
             entryPoints: [websecure]
             service: chaoz
             tls:
               certResolver: le
         services:
           chaoz:
             loadBalancer:
               serversTransport: chaoz
               healthCheck:
                 path: /healthz
                 scheme: https
               servers:
                 - url: "https://chaoz:8443"
         serversTransports:
           chaoz:
             serverName: chaoz-server
             rootCAs:
               - /etc/traefik/chaoz-cert.pem

5. Start the server once, so that it makes its certificate. Copy the certificate for the proxy.

       docker compose up -d chaoz
       docker compose cp chaoz:/data/tls/cert.pem chaoz-cert.pem
       docker compose logs chaoz

   The log shows the fingerprint.

6. Start the proxy and test the path.

       docker compose up -d
       curl https://chaoz.cyberdyne.example/v1/info

   The answer shows your address as `client`, not the address of the proxy.

### Rotate the master key

    docker compose stop chaoz
    docker run --rm chaoz-server key new > master-new.key
    chmod 400 master-new.key
    sudo chown 65532 master-new.key
    docker compose run --rm -v ./master-new.key:/master-new.key:ro chaoz key rotate --new-key-file /master-new.key
    sudo mv master-new.key master.key
    docker compose up -d chaoz

The command `key rotate` runs with the old key and encrypts the data with the new key.
Then the server starts with the new key file.

### Back up the data

    mkdir backup
    sudo chown 65532 backup
    docker compose stop chaoz
    docker compose run --rm -v ./backup:/backup chaoz backup /backup/copy-1
    docker compose start chaoz

The copy is encrypted with the same master key.
Keep the master key in a different place than the copy.

## Files

| Path in the data directory | Content |
|---|---|
| `server.db` | The encrypted database |
| `blobs/` | One sealed file for each attachment |
| `tls/cert.pem` | The self-signed certificate, public |
| `tls/key.sealed` | The key of the certificate, sealed |

## Caveats

- The operator of the server and each person with the master key can read all data (ADR-026).
- A client that connects to port 8443 directly sees a self-signed certificate and refuses it. Use the direct port only behind a proxy or for a test.
- `trusted_proxies` must hold only the proxy. A wider network lets each host in it set the client address.
- After `cert new`, the proxy refuses the server until it has the new `cert.pem`.
- The UDP port of the proxy must be open for HTTP/3. A client with no UDP path uses HTTP/2.
- The rate limit counts in memory. A restart of the server sets the counts to zero.
- `backup` and `key rotate` open the database themselves. Stop the server first.

## See also

`docs/principles.md`, ADR-026, ADR-027
