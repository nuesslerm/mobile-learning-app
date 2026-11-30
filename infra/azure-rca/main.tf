locals {
  location = "swedencentral"
  name     = "mla-rca"
}

resource "azapi_resource" "group" {
  type      = "Microsoft.Resources/resourceGroups@2024-03-01"
  name      = "rg-${local.name}"
  parent_id = "/subscriptions/${var.subscription_id}"
  location  = local.location
  tags      = { purpose = "rca" }
}

resource "azapi_resource" "network" {
  type      = "Microsoft.Network/virtualNetworks@2024-05-01"
  name      = local.name
  parent_id = azapi_resource.group.id
  location  = local.location
  body = {
    properties = {
      addressSpace = { addressPrefixes = ["10.240.0.0/16"] }
      subnets      = [{ name = "rca", properties = { addressPrefix = "10.240.1.0/24", defaultOutboundAccess = false } }]
    }
  }
}

resource "azapi_resource" "firewall" {
  type      = "Microsoft.Network/networkSecurityGroups@2024-05-01"
  name      = local.name
  parent_id = azapi_resource.group.id
  location  = local.location
  body = {
    properties = {
      securityRules = [{
        name = "deny-all-inbound"
        properties = {
          access                   = "Deny"
          direction                = "Inbound"
          priority                 = 100
          protocol                 = "*"
          sourceAddressPrefix      = "*"
          sourcePortRange          = "*"
          destinationAddressPrefix = "*"
          destinationPortRange     = "*"
        }
      }]
    }
  }
}

resource "azapi_resource" "address" {
  type      = "Microsoft.Network/publicIPAddresses@2024-05-01"
  name      = local.name
  parent_id = azapi_resource.group.id
  location  = local.location
  body = {
    sku = { name = "Standard" }
    properties = {
      publicIPAllocationMethod = "Static"
      publicIPAddressVersion   = "IPv4"
    }
  }
}

resource "azapi_resource" "interface" {
  type      = "Microsoft.Network/networkInterfaces@2024-05-01"
  name      = local.name
  parent_id = azapi_resource.group.id
  location  = local.location
  body = {
    properties = {
      networkSecurityGroup = { id = azapi_resource.firewall.id }
      ipConfigurations = [{
        name = "primary"
        properties = {
          subnet                    = { id = "${azapi_resource.network.id}/subnets/rca" }
          publicIPAddress           = { id = azapi_resource.address.id }
          privateIPAllocationMethod = "Dynamic"
        }
      }]
    }
  }
}

resource "azapi_resource" "vm" {
  type      = "Microsoft.Compute/virtualMachines@2024-07-01"
  name      = local.name
  parent_id = azapi_resource.group.id
  location  = local.location
  body = {
    properties = {
      hardwareProfile = { vmSize = var.vm_size }
      storageProfile = {
        imageReference = {
          publisher = "Canonical"
          offer     = "ubuntu-24_04-lts"
          sku       = "server-arm64"
          version   = "24.04.202611170"
        }
        osDisk = {
          name         = "${local.name}-os"
          createOption = "FromImage"
          diskSizeGB   = 64
          deleteOption = "Delete"
          managedDisk  = { storageAccountType = "StandardSSD_LRS" }
        }
      }
      osProfile = {
        computerName  = local.name
        adminUsername = "azureuser"
        customData    = filebase64("${path.module}/cloud-init.yml")
        linuxConfiguration = {
          disablePasswordAuthentication = true
          provisionVMAgent              = true
          ssh = {
            publicKeys = [{
              path    = "/home/azureuser/.ssh/authorized_keys"
              keyData = trimspace(var.administrator_public_key)
            }]
          }
        }
      }
      networkProfile = {
        networkInterfaces = [{ id = azapi_resource.interface.id, properties = { primary = true } }]
      }
      diagnosticsProfile = {
        bootDiagnostics = { enabled = false }
      }
    }
  }
}

output "resource_group" {
  value = azapi_resource.group.name
}

output "vm_name" {
  value = azapi_resource.vm.name
}
