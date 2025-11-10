use anyhow::{Context, Result};
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::os;
use std::str::FromStr;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;
use tokio::task;
use crate::WalletBalance;
// get from env variable
use std::env;
use lazy_static::lazy_static;
use dotenv::dotenv;

const ETHERSCAN_API_V2_URL: &str = "https://api.etherscan.io/v2/api";
lazy_static! {
    static ref ETHERSCAN_API_KEY: String = {
        dotenv().ok(); // Ensure .env is loaded
        env::var("ETHERSCAN_API_KEY")
            .expect("ETHERSCAN_API_KEY not set")
    };
}

struct CacheEntry<T> {
    value: T,
    timestamp: Instant,
}

static ETH_BALANCE_CACHE: Lazy<Mutex<HashMap<String, CacheEntry<WalletBalance>>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));

static ERC20_BALANCE_CACHE: Lazy<Mutex<HashMap<(String, String), CacheEntry<String>>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));

const CACHE_TTL: Duration = Duration::from_secs(60);

#[derive(Debug, Deserialize)]
struct EtherscanResponse<T> {
    status: String,
    message: String,
    result: T,
}

#[derive(Serialize)]
pub struct CombinedBalanceInfo {
    pub address: String,
    pub network: String,
    pub balance: String,
    pub denomination: String,
    pub symbol: String,
    pub name: String,
}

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

fn is_valid_eth_address(address: &str) -> bool {
    let addr = address.strip_prefix("0x").unwrap_or(address);
    addr.len() == 40 && addr.chars().all(|c| c.is_ascii_hexdigit())
}

pub async fn get_balance(address: &str) -> Result<WalletBalance> {
    if !is_valid_eth_address(address) {
        anyhow::bail!("Invalid Ethereum address: {}", address);
    }

    let addr = address.to_lowercase();

    // Check cache first
    {
        let cache_guard = ETH_BALANCE_CACHE.lock().await;
        if let Some(entry) = cache_guard.get(&addr) {
            if entry.timestamp.elapsed() < CACHE_TTL {
                return Ok(entry.value.clone());
            }
        }
    }

    // Fetch fresh balance
    let url = format!(
        "{}?chainid=1&module=account&action=balance&address={}&tag=latest&apikey={}",
        ETHERSCAN_API_V2_URL, addr, ETHERSCAN_API_KEY.as_str()
    );
    let resp_str = reqwest::get(&url).await?.text().await?;
    let resp: EtherscanResponse<String> =
        serde_json::from_str(&resp_str).context("Failed to parse balance response")?;

    if resp.status != "1" {
        anyhow::bail!("Etherscan error: {} - {}", resp.status, resp.message);
    }

    let wei_balance = u128::from_str(&resp.result).unwrap_or(0);
    let eth_balance = wei_to_eth(wei_balance);

    let balance = WalletBalance::new(addr.clone(), eth_balance, "ethereum".to_string(), "ETH".to_string());

    // Update cache
    {
        let mut cache_guard = ETH_BALANCE_CACHE.lock().await;
        cache_guard.insert(addr, CacheEntry { value: balance.clone(), timestamp: Instant::now() });
    }

    Ok(balance)
}

pub async fn get_erc20_balance(token_contract: &str, wallet: &str) -> Result<String> {
    if !is_valid_eth_address(token_contract) {
        anyhow::bail!("Invalid ERC20 contract address: {}", token_contract);
    }
    if !is_valid_eth_address(wallet) {
        anyhow::bail!("Invalid wallet address: {}", wallet);
    }

    let token_key = (token_contract.to_lowercase(), wallet.to_lowercase());

    // Check cache first
    {
        let cache_guard = ERC20_BALANCE_CACHE.lock().await;
        if let Some(entry) = cache_guard.get(&token_key) {
            if entry.timestamp.elapsed() < CACHE_TTL {
                return Ok(entry.value.clone());
            }
        }
    }

    // Fetch fresh ERC20 token balance
    let url = format!(
        "{}?chainid=1&module=account&action=tokenbalance&address={}&contractaddress={}&tag=latest&apikey={}",
        ETHERSCAN_API_V2_URL, wallet, token_contract, ETHERSCAN_API_KEY.as_str()
    );
    let resp_str = reqwest::get(&url).await?.text().await?;
    let resp: EtherscanResponse<String> =
        serde_json::from_str(&resp_str).context("Failed to parse token balance response")?;

    if resp.status != "1" {
        eprintln!("Etherscan token balance warning: {} - {}", resp.status, resp.message);
        return Ok("0".to_string());
    }

    let wei_balance = u128::from_str(&resp.result).unwrap_or(0);
    let balance_str = wei_to_eth(wei_balance);

    // Update cache
    {
        let mut cache_guard = ERC20_BALANCE_CACHE.lock().await;
        cache_guard.insert(token_key, CacheEntry { value: balance_str.clone(), timestamp: Instant::now() });
    }

    Ok(balance_str)
}

// YOUR CURRENT get_combined_balance() 
pub async fn get_combined_balance(
    address: &str,
    token_contract: Option<&str>,
) -> Result<WalletBalance> {
    let eth_balance = get_balance(address).await?;

    if let Some(token_addr) = token_contract {
        let token_balance = get_erc20_balance(token_addr, address)
            .await
            .unwrap_or_else(|e| {
                eprintln!("Warning: ERC20 token balance fetch failed: {}", e);
                "0".to_string()
            });

        if let Ok(token_balance_f64) = token_balance.parse::<f64>() {
            if token_balance_f64 > 0.0 {
                return Ok(WalletBalance::new(
                    eth_balance.address,
                    token_balance,
                    "ethereum".to_string(),
                    "ERC20".to_string(),
                ));
            }
        }
    }

    Ok(eth_balance)
}

pub async fn get_balances_for_addresses(addresses: &[String]) -> Result<Vec<WalletBalance>> {
    let mut handles = Vec::new();

    for addr in addresses.iter() {
        let addr_clone = addr.clone();
        let handle = task::spawn(async move {
            match get_balance(&addr_clone).await {
                Ok(balance) => balance,
                Err(_) => WalletBalance::new(addr_clone, "0".to_string(), "ethereum".to_string(), "ETH".to_string()),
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
