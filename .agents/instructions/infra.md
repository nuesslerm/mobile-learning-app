# Infrastructure

Loaded when working under `infra/`. The always-on rules live in the root `AGENTS.md`.

- The Mac (OrbStack, over Tailscale: `infra/local-rca`) and Azure (`infra/azure-rca`) are the test targets of the agent service. `infra/azure` holds the CI identity and the blob cache.
- `infra/oracle-cloud` is retired. It stays for its Terraform state and its records: nothing new deploys there. Never destroy its state or the vault secrets it names.
- Check in with the owner only for real billing, or before destroying state that nothing can rebuild.
- Secrets reach a machine through the vault: `clis/secrets/AGENTS.md` and `docs/solutions/infra/deploy-to-vm-and-ci-secrets-policy.md`.
