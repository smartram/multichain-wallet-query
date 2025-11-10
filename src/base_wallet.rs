//! Base network wallet balance checking with ERC20 support using mainnet.base.org JSON-RPC

use anyhow::{Context, Result};
use serde::Deserialize;
use crate::WalletBalance;
use tokio::task;
const BASE_RPC_URL: &str = "https://mainnet.base.org";

#[derive(Debug, Deserialize)]
struct JsonRpcResponse {
    result: Option<String>,
    error: Option<JsonRpcError>,
}

#[derive(Debug, Deserialize)]
struct JsonRpcError {
    code: i32,
    message: String,
}

// Converts wei (u128) to decimal string ETH with up to 18 decimals
fn wei_to_eth(wei: u128) -> String {
    let whole = wei / 1_000_000_000_000_000_000u128;
    let fraction = wei % 1_000_000_000_000_000_000u128;
    if fraction == 0 {
        whole.to_string()
    } else {
        let frac_str_full = format!("{:018}", fraction);
        let frac_str = frac_str_full.trim_end_matches('0');
        format!("{}.{}", whole, frac_str)
    }
}


/// Get native Base token balance using eth_getBalance JSON-RPC
pub async fn get_balance(address: &str) -> Result<WalletBalance> {
    #[derive(serde::Serialize)]
    struct JsonRpcRequest {
        jsonrpc: String,
        method: String,
        params: Vec<String>,
        id: u64,
    }

    let normalized_address = if address.starts_with("0x") {
        address.to_string()
    } else {
        format!("0x{}", address)
    };

    let request = JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        method: "eth_getBalance".to_string(),
        params: vec![normalized_address.clone(), "latest".to_string()],
        id: 1,
    };

    let client = reqwest::Client::new();
    let resp = client
        .post(BASE_RPC_URL)
        .json(&request)
        .send()
        .await
        .context("Failed eth_getBalance HTTP request")?;

    if !resp.status().is_success() {
        anyhow::bail!("eth_getBalance HTTP error: {}", resp.status());
    }

    let rpc_resp: JsonRpcResponse = resp.json().await.context("Failed to parse eth_getBalance response")?;

    if let Some(error) = rpc_resp.error {
        anyhow::bail!("eth_getBalance RPC error {}: {}", error.code, error.message);
    }

    let balance_hex = rpc_resp.result.ok_or_else(|| anyhow::anyhow!("eth_getBalance missing result"))?;

    let balance_wei = u128::from_str_radix(balance_hex.trim_start_matches("0x"), 16).unwrap_or(0);
    let balance_decimal = wei_to_eth(balance_wei);

    Ok(WalletBalance::new(normalized_address, balance_decimal, "base".to_string(), "ETH".to_string()))
}

/// Get ERC20 token balance using eth_call JSON-RPC for Base network
pub async fn get_erc20_balance(token_contract: &str, wallet_address: &str) -> Result<String> {
    #[derive(serde::Serialize)]
    struct JsonRpcRequest {
        jsonrpc: String,
        method: String,
        params: Vec<serde_json::Value>,
        id: u64,
    }

    const BALANCE_OF_SELECTOR: &str = "70a08231";

    let token_addr = if token_contract.starts_with("0x") {
        token_contract.to_string()
    } else {
        format!("0x{}", token_contract)
    };
    let wallet_addr = if wallet_address.starts_with("0x") {
        wallet_address.to_string()
    } else {
        format!("0x{}", wallet_address)
    };

    let mut data = hex::decode(BALANCE_OF_SELECTOR).unwrap();
    let wallet_clean = wallet_addr.trim_start_matches("0x");
    let padded_wallet = format!("{:0>64}", wallet_clean);
    let padded_bytes = hex::decode(padded_wallet).context("Wallet address ABI encoding failed")?;
    data.extend(padded_bytes);
    let call_data = format!("0x{}", hex::encode(data));

    #[derive(serde::Serialize)]
    struct CallParams {
        to: String,
        data: String,
    }

    let request = JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        method: "eth_call".to_string(),
        params: vec![serde_json::to_value(CallParams { to: token_addr, data: call_data }).unwrap(), "latest".into()],
        id: 1,
    };

    let client = reqwest::Client::new();
    let resp = client
        .post(BASE_RPC_URL)
        .json(&request)
        .send()
        .await
        .context("Failed eth_call HTTP request")?;

    if !resp.status().is_success() {
        anyhow::bail!("eth_call HTTP error: {}", resp.status());
    }

    let rpc_resp: JsonRpcResponse = resp.json().await.context("Failed to parse eth_call response")?;

    if let Some(error) = rpc_resp.error {
        eprintln!("eth_call RPC error {}: {}", error.code, error.message);
        return Ok("0".to_string());
    }

    let balance_hex = rpc_resp.result.unwrap_or_else(|| "0x0".to_string());
    let balance_wei = u128::from_str_radix(balance_hex.trim_start_matches("0x"), 16).unwrap_or(0);
    Ok(wei_to_eth(balance_wei))
}

/// Combined balance: prioritizes ERC20 token balance if > 0, else native balance
pub async fn get_combined_balance(address: &str, token_contract: Option<&str>) -> Result<WalletBalance> {
    let native_balance = get_balance(address).await?;

    if let Some(token) = token_contract {
        if let Ok(token_balance) = get_erc20_balance(token, address).await {
            if let Ok(val) = token_balance.parse::<f64>() {
                if val > 0.0 {
                    return Ok(WalletBalance::new(native_balance.address, token_balance, "base".to_string(), "ERC20".to_string()));
                }
            }
        }
    }

    Ok(native_balance)
}

// Your existing balance fetching functions...

/// Query balances for multiple Base network addresses concurrently.
/// Returns Vec<WalletBalance> with zero-balance fallback on error.
pub async fn get_balances_for_addresses(addresses: &[String]) -> Result<Vec<WalletBalance>> {
    let mut handles = Vec::new();

    for addr in addresses.iter() {
        let addr_clone = addr.clone();
        let handle = task::spawn(async move {
            match get_balance(&addr_clone).await {
                Ok(balance) => balance,
                Err(_) => WalletBalance::new(addr_clone, "0".to_string(), "base".to_string(), "BASE".to_string()),
            }
        });
        handles.push(handle);
    }

    let mut balances = Vec::new();
    for handle in handles {
        balances.push(handle.await.expect("Task panicked"));
    }

    Ok(balances)
}
