output "website_url" {
  description = "The support and privacy pages."
  value       = "https://${var.domain_name}"
}

output "api_url" {
  description = "Base URL of the API, for the iOS release build."
  value       = "https://${local.api_domain}"
}

output "website_bucket" {
  description = "Where the frontend build (frontend/dist) is uploaded."
  value       = module.site_bucket.id
}

output "website_distribution_id" {
  description = "CloudFront distribution to refresh after an upload."
  value       = aws_cloudfront_distribution.site.id
}

output "api_repository_url" {
  description = "ECR repository for API images."
  value       = aws_ecr_repository.api.repository_url
}

output "deploy_role_arn" {
  description = "Role that GitHub Actions on main assumes to deploy."
  value       = aws_iam_role.deploy.arn
}

output "name_servers" {
  description = "Add these as an NS record for the domain where its parent domain's DNS is kept."
  value       = aws_route53_zone.main.name_servers
}
