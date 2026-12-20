# Infrastructure

Every AWS resource is created and changed here, with Terraform. Nothing has been applied yet, and `terraform apply` needs the owner's go ahead.

| Folder | What it holds |
|---|---|
| `state/` | The encrypted bucket for Terraform state. Applied once, first. |
| `.` | Everything else. Only the provider setup for now. |

Check the code without an AWS account:

```bash
terraform fmt -check -recursive
terraform init -backend=false && terraform validate
terraform -chdir=state init -backend=false && terraform -chdir=state validate
```

## First use

1. Apply `state/`. Its own state starts as a local file.
2. Add an `s3` backend to `state/` that points to the new bucket with the key `state.tfstate`, then run `terraform init -migrate-state`, so no state stays on a laptop.
3. Here, run `terraform init -backend-config="bucket=<output of step 1>" -backend-config="key=<environment>.tfstate"`.
