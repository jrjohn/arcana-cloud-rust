# Inter-layer gRPC authentication

Every gRPC service except health requires credentials. Two kinds are used,
depending on who is expected to call the service.

| gRPC service | Caller | Credential |
|---|---|---|
| `grpc.health.v1.Health` | probes | none |
| `RepositoryService`, `SessionRepositoryService` (repository tier) | service tier | shared secret |
| `UserService`, `AuthService` (service tier / monolith) | controller tier | shared secret |
| `WorkerService` | internal workers | shared secret |
| `JobQueueService` | external clients | user JWT (`authorization: Bearer <access token>`) |

`UserService` and `AuthService` take no end-user identity: the controller has
already authenticated the user over REST before it calls them, and names the
user and session in `Logout`. They are
therefore inter-layer endpoints, not a public API; external clients use REST.

Calls without a valid credential are rejected with `UNAUTHENTICATED` before
they reach the service implementation.

## Shared secret

| Setting | Value |
|---|---|
| Environment variable | `GRPC_SHARED_SECRET` |
| Metadata key | `x-internal-auth` |
| Minimum length | 32 characters |
| Default | none |

- Every process that serves or calls an inter-layer endpoint (monolith,
  controller, service and repository tiers) reads `GRPC_SHARED_SECRET` at
  startup and **refuses to start** if it is unset or shorter than 32
  characters. All tiers must use the same value.
- Clients attach the secret to every call in the `x-internal-auth` metadata
  entry (`InternalAuth::client_interceptor`).
- Servers hash the presented value with SHA-256 and compare it with the hash
  of the configured secret in constant time
  (`InternalAuth::server_interceptor`).
- The names and the minimum length are the same in every Arcana Cloud
  implementation, so tiers written in different languages interoperate.

Implementation: `crates/arcana-proto/src/internal_auth.rs`.

Generate a value with:

```bash
openssl rand -hex 32
```

## Deployment

- **Docker Compose** (`deployment/layered/docker-compose.yml`,
  `deployment/monolithic/docker-compose.yml`): export `GRPC_SHARED_SECRET`
  before `docker compose up`; compose refuses to interpolate without it.
  gRPC ports are `expose`d on the compose network only and are not published
  to the host. Publish one explicitly only if an external gRPC client needs it.
- **Kubernetes** (`deployment/kubernetes/base/secrets.yaml`): set
  `GRPC_SHARED_SECRET` in the `arcana-secrets` Secret; it ships empty, so pods
  fail to start until a real value is provided.
- **CI**: the Jenkinsfile (layered compose stage) and
  `scripts/kind-smoke-test.sh` (kind stage) generate a fresh random secret on
  every run; no secret is committed.

## Rotation

The secret is read once at startup. To rotate, update the value for all tiers
and restart them together; a tier running with the old value is rejected by
the others until it is restarted.
