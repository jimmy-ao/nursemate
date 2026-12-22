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

output "api_function_name" {
  description = "Lambda function to update with a new image."
  value       = aws_lambda_function.api.function_name
}

output "deploy_role_arn" {
  description = "Role that GitHub Actions on main assumes to deploy."
  value       = aws_iam_role.deploy.arn
}

output "name_servers" {
  description = "The zone's name servers. With parent_domain_name set, Terraform adds them to the parent zone; otherwise set them at the registrar."
  value       = aws_route53_zone.main.name_servers
}
