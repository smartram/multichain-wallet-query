use std::vec;

use clap::{Parser, Subcommand};
use wallet_balance::{
    arbitrum_wallet, base_wallet, bitcoin_wallet, ethereum_wallet, polygon_wallet, tron_wallet
    // Add other wallet imports if you have
};

#[derive(Parser)]
#[command(author="Venkata Edara", version, about, long_about = None)]
struct Cli {
    #[command(subcommand)]
    wallet: WalletCommand,
}

#[derive(Subcommand)]
enum WalletCommand {
    Ethereum {
        #[arg(required = true)]
        addresses: Vec<String>,
        #[arg(long)]
        token_contract: Option<String>,
        #[arg(long)]
        json: bool,
    },
    Bitcoin {
         #[arg(required = true)]
        addresses: Vec<String>,
        #[arg(long)]
        history: bool,
    },
    Arbitrum {
        #[arg(required = true)]
        addresses: Vec<String>,
        #[arg(long)]
        token_contract: Option<String>,
    },
    Polygon {
        #[arg(required = true)]
        addresses: Vec<String>,
        #[arg(long)]
        token_contract: Option<String>,
    },
    Base {
        #[arg(required = true)]
        addresses: Vec<String>,
        #[arg(long)]
        token_contract: Option<String>,
    },
    Tron {
        address: String,
    },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.wallet {
           WalletCommand::Ethereum {
            addresses,
            token_contract,
            json,
        } => {
            if json {
                for address in &addresses {
                    let info = ethereum_wallet::get_combined_balance(address, token_contract.as_deref()).await?;
                    println!("{}", info.balance);
                }
            } else {
                let balances = ethereum_wallet::get_balances_for_addresses(&addresses).await?;
                for bal in balances {
                    if let Some(token) = token_contract.as_deref() {
                        let token_balance = ethereum_wallet::get_combined_balance(&bal.address, Some(token)).await?;
                        println!("Balance for {}: {} {}", bal.address, token_balance.balance, token_balance.denomination);
                    } else {
                        println!("Balance for {}: {} {}", bal.address, bal.balance, bal.denomination);
                    }
                }
            }
        }
        WalletCommand::Bitcoin { addresses, history } => {
            
            let balances = bitcoin_wallet::get_balances_for_addresses(&addresses).await?;
            for bal in balances {
                println!("Balance for {}: {} {}", bal.address, bal.balance, bal.denomination);

                if history {
                    let txs = bitcoin_wallet::get_recent_transactions(&bal.address, 3).await?;
                    println!("Recent transactions for {}:", bal.address);
                    for tx in txs {
                        println!("{}", tx.txid);
                    }
                }
            }
        }
        WalletCommand::Arbitrum {
            addresses,
            token_contract,
        } => {
            let balances = arbitrum_wallet::get_balances_for_addresses(&addresses).await?;

            for bal in balances {
                if let Some(token) = token_contract.as_deref() {
                    let token_bal = arbitrum_wallet::get_combined_balance(&bal.address, Some(token)).await?;
                    println!("Balance for {}: {} {}", bal.address, token_bal.balance, token_bal.denomination);
                } else {
                    println!("Balance for {}: {} {}", bal.address, bal.balance, bal.denomination);
                }
             }
            }
        WalletCommand::Polygon {
                addresses,
                token_contract,
            } => {
                let balances = polygon_wallet::get_balances_for_addresses(&addresses).await?;

                for bal in balances {
                    if let Some(token) = token_contract.as_deref() {
                        let token_bal = polygon_wallet::get_combined_balance(&bal.address, Some(token)).await?;
                        println!("Balance for {}: {} {}", bal.address, token_bal.balance, token_bal.denomination);
                    } else {
                        println!("Balance for {}: {} {}", bal.address, bal.balance, bal.denomination);
                    }
                }
            }
        WalletCommand::Base {
            addresses,
            token_contract,
        } => {
            let balances = base_wallet::get_balances_for_addresses(&addresses).await?;

            for bal in balances {
                if let Some(token) = token_contract.as_deref() {
                    let token_bal = base_wallet::get_combined_balance(&bal.address, Some(token)).await?;
                    println!("Balance for {}: {} {}", bal.address, token_bal.balance, token_bal.denomination);
                } else {
                    println!("Balance for {}: {} {}", bal.address, bal.balance, bal.denomination);
                }
            }
        }
        WalletCommand::Tron {
            address,
        } => {
                let bal = tron_wallet::get_balance(&address).await?;
                println!("Balance: {} {}", bal.balance, bal.denomination);
            }
    }
    Ok(())
}
