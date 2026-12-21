data "aws_caller_identity" "current" {}
data "aws_partition" "current" {}
data "aws_region" "current" {}

# The domain's public zone, delegated from the parent domain's zone below.
resource "aws_route53_zone" "main" {
  name    = var.domain_name
  comment = "NurseMate ${var.environment}: website and API"

  lifecycle {
    # A new zone gets new name servers, which would break the delegation.
    prevent_destroy = true
  }
}

data "aws_route53_zone" "parent" {
  count    = var.parent_domain_name == null ? 0 : 1
  provider = aws.parent_dns
  name     = var.parent_domain_name
}

resource "aws_route53_record" "delegation" {
  count    = var.parent_domain_name == null ? 0 : 1
  provider = aws.parent_dns
  zone_id  = data.aws_route53_zone.parent[0].zone_id
  name     = var.domain_name
  type     = "NS"
  ttl      = 3600
  records  = aws_route53_zone.main.name_servers
}

locals {
  name       = "nursemate-${var.environment}"
  account_id = data.aws_caller_identity.current.account_id
  production = var.environment == "prod"
  api_domain = "api.${var.domain_name}"

  # Dev runs smaller and in one Availability Zone to save cost. It holds
  # demo data only, so it doesn't need prod's availability.
  api_count  = coalesce(var.api_desired_count, local.production ? 2 : 1)
  db_class   = coalesce(var.db_instance_class, local.production ? "db.t4g.small" : "db.t4g.micro")
  api_cpu    = local.production ? 512 : 256
  api_memory = local.production ? 1024 : 512
}
