variable "environment" {
  description = "Deployment environment, used in names and tags. Each environment has its own AWS account."
  type        = string

  validation {
    condition     = contains(["dev", "prod"], var.environment)
    error_message = "environment must be dev or prod."
  }
}

variable "domain_name" {
  description = "Domain of the website, for example nursemate.example. Terraform creates its Route 53 hosted zone in this account. The API is served at api.<domain_name>."
  type        = string
}

variable "alert_email" {
  description = "Where alarms and budget alerts are sent. AWS asks this address to confirm the subscription."
  type        = string
}

variable "monthly_budget_usd" {
  description = "Monthly cost budget. An email is sent at 80% forecast and 100% actual."
  type        = number
  default     = 150
}

variable "api_image_tag" {
  description = "Tag of the API image in ECR to run. Tags are immutable, so each release has its own."
  type        = string
}

variable "api_desired_count" {
  description = "API tasks to run. Null picks 2 in prod (one per Availability Zone) and 1 in dev."
  type        = number
  default     = null
}

variable "db_instance_class" {
  description = "RDS instance size (Graviton). Null picks db.t4g.small in prod and db.t4g.micro in dev."
  type        = string
  default     = null
}

variable "github_repository" {
  description = "GitHub repository (owner/name) whose main branch may deploy the website and push API images, through OIDC."
  type        = string
  default     = "jimmy-ao/nursemate"
}

variable "parent_domain_name" {
  description = "Parent domain whose Route 53 zone delegates domain_name, for example archnops.com. Null when domain_name is a registered domain of its own."
  type        = string
  default     = null
}

variable "parent_dns_profile" {
  description = "AWS profile for the account holding the parent domain's zone, for local runs. Null in CI, where parent_dns_role_arn is used."
  type        = string
  default     = null
}

variable "parent_dns_role_arn" {
  description = "Role in the parent domain's account that may change its Route 53 records, assumed in CI. Null for local runs."
  type        = string
  default     = null
}
