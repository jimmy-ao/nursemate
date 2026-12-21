# Infrastructure

Every AWS resource is created and changed here, with Terraform. **Nothing has been applied yet**, and `terraform apply` needs the owner's go ahead. Each environment (`dev`, `prod`) has its own AWS account, in eu-west-1 (Ireland).

| File | What it creates |
|---|---|
| `network.tf` | VPC over two Availability Zones with private subnets only and no route out of the VPC. The API function reaches S3 through a gateway endpoint and Secrets Manager through an interface endpoint (one zone in dev). Flow logs. |
| `kms.tf` | Three keys, rotated yearly: health data, logs and alerts, and the public website. |
| `frontend.tf` | The website (support and privacy pages): private S3 bucket, CloudFront with origin access control and security headers, WAF, ACM certificate (us-east-1, as CloudFront requires) and Route 53 records. |
| `api.tf` | The API: ECR repository (immutable tags, scanned), the Axum server on Lambda (Graviton, Lambda Web Adapter) in the private subnets, regional API Gateway with its own WAF, `api.<domain>` (TLS 1.2 or later), throttling, access logs without bodies or query strings. |
| `database.tf` | Aurora PostgreSQL 17 Serverless v2, encrypted, TLS required, password kept and rotated by RDS in Secrets Manager, logs that never quote statements or row values. Dev pauses after five idle minutes; prod has two instances in two zones and never pauses. |
| `prescriptions.tf` | The private bucket for prescription photos. |
| `security.tf` | CloudTrail (every Region, log file validation, and every read and write of a prescription photo), GuardDuty, IAM Access Analyzer. |
| `backup.tf` | AWS Backup: daily backups of the database and the photos, copied to eu-north-1 (Stockholm) so a copy stays in the EEA. |
| `operations.tf` | Alarms and a monthly budget, sent by email. |
| `github.tf` | A role that GitHub Actions on `main` assumes through OIDC to upload the website and push API images. No access keys. |

Health data (database, photos, backups and their copies) stays in the EEA. CloudFront carries only the static website; the API has its own API Gateway.

## Check without an AWS account

```bash
terraform fmt -check -recursive
terraform init -backend=false && terraform validate
uvx checkov -d . --config-file .checkov.yaml
```

CI runs the first three and Trivy. `.checkov.yaml` lists the checks skipped on purpose, with the reason for each.

## First use

Terraform state goes in the shared Archnops state bucket (Shared Services account, eu-north-1), one key per environment. You need three signed-in profiles: the NurseMate account, `Shared-Services/TerraformState` for the state, and `archnops/Plus`, which holds the `archnops.com` zone.

1. Write `backend.hcl` (never committed): `bucket = "<shared state bucket>"`, `key = "nursemate/<environment>.tfstate"`, `profile = "Shared-Services/TerraformState"`. Run `terraform init -backend-config=backend.hcl`.
2. Write `<environment>.tfvars` (never committed): `environment`, `domain_name`, `alert_email`, `api_image_tag`, `parent_domain_name` and `parent_dns_profile`.
3. Create the zone and its delegation first: `AWS_PROFILE=<NurseMate profile> terraform apply -var-file=<environment>.tfvars -target=aws_route53_record.delegation`. Wait until `dig NS <domain>` shows the zone's `name_servers`, or the certificates can't be validated.
4. Create the image repository (`terraform apply -var-file=<environment>.tfvars -target=aws_ecr_repository.api`), build and push the API image (`backend/Dockerfile`, linux/arm64) with the tag set in `api_image_tag`, then `terraform plan -var-file=<environment>.tfvars`, review it, and apply it.
5. Confirm the alarm email subscription. Upload `frontend/dist` to the `website_bucket` output and refresh the `website_distribution_id`.

Dev is sized down to save cost: the database pauses when idle (the first request after a pause waits about 15 seconds while it resumes), one Aurora instance, 512 MB for the function and the Secrets Manager endpoint in one zone. Prod keeps two Aurora instances that never pause, 1024 MB and endpoints in both zones. The security controls (WAF, KMS, CloudTrail, GuardDuty, backups) are the same in both.

The `dev` environment runs the API with `APP_ENV=development`, so demo sign-in works there with demo data only. `prod` refuses to start until Pro Santé Connect sign-in replaces it.

## Before any real patient data

Production gates from `CLAUDE.md` that this code doesn't do yet: sign the AWS HDS addendum and DPA, write the DPIA, and replace demo sign-in with Pro Santé Connect. Also still to add:

- a database user for the API with only the rights it needs, instead of the RDS main user;
- WAF and CloudFront access logs, and S3 server access logs;
- a scheduled job for removing unfinished photo uploads (today the API does it every ten minutes while it runs, which on Lambda is only while it handles requests);
- DNSSEC signing for the domain's zone (with a DS record in the parent domain) and Route 53 query logs;
- a tested restore from backup (runbook);
- a GitHub Actions workflow that uses the deploy role.
