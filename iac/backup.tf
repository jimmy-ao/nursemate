# Daily backups of the database and prescription photos, copied to Stockholm
# so a copy stays in the EEA if Ireland is lost. Restores must be tested: see
# docs/runbooks.

resource "aws_backup_vault" "main" {
  name        = local.name
  kms_key_arn = aws_kms_key.data.arn
}

resource "aws_kms_key" "backup_copy" {
  provider                = aws.backup
  description             = "${local.name}: backup copies in Stockholm"
  enable_key_rotation     = true
  deletion_window_in_days = 30
  # Same as the health data key: IAM policies decide who uses it.
  policy = data.aws_iam_policy_document.data_key.json
}

resource "aws_backup_vault" "copy" {
  provider    = aws.backup
  name        = "${local.name}-copy"
  kms_key_arn = aws_kms_key.backup_copy.arn
}

locals {
  backup_days = local.production ? 35 : 7
}

resource "aws_backup_plan" "main" {
  name = local.name

  rule {
    rule_name         = "daily"
    target_vault_name = aws_backup_vault.main.name
    schedule          = "cron(0 2 * * ? *)"
    start_window      = 60
    completion_window = 360

    lifecycle {
      delete_after = local.backup_days
    }

    copy_action {
      destination_vault_arn = aws_backup_vault.copy.arn

      lifecycle {
        delete_after = local.backup_days
      }
    }
  }
}

data "aws_iam_policy_document" "backup_assume" {
  statement {
    actions = ["sts:AssumeRole"]

    principals {
      type        = "Service"
      identifiers = ["backup.amazonaws.com"]
    }
  }
}

resource "aws_iam_role" "backup" {
  name               = "${local.name}-backup"
  assume_role_policy = data.aws_iam_policy_document.backup_assume.json
}

resource "aws_iam_role_policy_attachment" "backup" {
  for_each = toset([
    "service-role/AWSBackupServiceRolePolicyForBackup",
    "service-role/AWSBackupServiceRolePolicyForRestores",
    "AWSBackupServiceRolePolicyForS3Backup",
    "AWSBackupServiceRolePolicyForS3Restore",
  ])

  role       = aws_iam_role.backup.name
  policy_arn = "arn:${data.aws_partition.current.partition}:iam::aws:policy/${each.key}"
}

resource "aws_backup_selection" "main" {
  name         = local.name
  plan_id      = aws_backup_plan.main.id
  iam_role_arn = aws_iam_role.backup.arn
  resources = [
    aws_db_instance.main.arn,
    module.prescriptions_bucket.arn,
  ]
}
