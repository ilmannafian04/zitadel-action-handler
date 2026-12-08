# ZITADEL Action Handler

Receives ZITADEL Actions v2 callbacks and returns a response based on your configuration.

## Quick start

1. Create a REST Call target with a URL ending in `/actions/add-organization-claim` that your ZITADEL instance can reach.
2. Copy the [example config](config.example.yaml) and start the handler with the target’s signing key.

   ```sh
   cp config.example.yaml config.yaml
   ZITADEL_ADD_ORGANIZATION_CLAIM_SIGNING_KEY='<target signing key>' cargo run --locked
   ```

3. Attach the target to a `PreAccessToken` execution to add an `organization_id` claim to the access token. [ZITADEL Actions guide](https://zitadel.com/docs/guides/integrate/actions/usage)

Check the running handler with `curl http://localhost:8080/healthz`.

## Configuration

The handler reads `config.yaml` by default. Set `CONFIG_PATH` to use a different file.

Each named entry under `endpoints` defines a `POST /actions/<name>` route and accepts these fields.

| Field | Description |
| --- | --- |
| `type` | Handler type. The only supported value is `transform`. |
| `config.jq` | jq filter that takes the callback JSON and returns exactly one JSON value as the response. |
| `signing-key-env` | Name of the environment variable containing the target’s signing key. |
| `signing-key` | Target signing key supplied directly in the config. |

Set either signing field to verify callback signatures.
