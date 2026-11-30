variable "budget_start_date" {
  description = "First day of the month when Azure starts tracking the subscription budget."
  type        = string
  default     = "2026-11-01T00:00:00Z"
}

locals {
  budget_name        = "mla-monthly-spend"
  budget_amount      = 20
  budget_checkpoints = [0.5, 2, 5, 10, 20]
  budget_recipient   = "nuesslerm@gmail.com"
}

resource "azapi_resource" "budget" {
  type      = "Microsoft.Consumption/budgets@2024-08-01"
  name      = local.budget_name
  parent_id = local.subscription

  body = {
    properties = {
      amount     = local.budget_amount
      category   = "Cost"
      timeGrain  = "Monthly"
      timePeriod = { startDate = var.budget_start_date }
      notifications = {
        for amount in local.budget_checkpoints : "actual_${replace(format("%.2f", amount), ".", "_")}" => {
          enabled       = true
          operator      = "GreaterThanOrEqualTo"
          threshold     = amount * 100 / local.budget_amount
          thresholdType = "Actual"
          contactEmails = [local.budget_recipient]
        }
      }
    }
  }
}
