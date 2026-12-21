data "aws_caller_identity" "current" {}
data "aws_partition" "current" {}
data "aws_region" "current" {}

data "aws_route53_zone" "main" {
  name = var.domain_name
}

locals {
  name       = "nursemate-${var.environment}"
  account_id = data.aws_caller_identity.current.account_id
  production = var.environment == "prod"
  api_domain = "api.${var.domain_name}"
}
