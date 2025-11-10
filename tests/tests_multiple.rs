use anyhow::Result;
use wallet_balance::{ethereum_wallet, base_wallet, arbitrum_wallet, polygon_wallet};

// Test parallel balance retrieval for multiple valid Ethereum addresses
#[tokio::test]
async fn test_get_eth_balances_for_multiple_addresses() -> Result<()> {
    let addresses = vec![
        "0xde0B295669a9FD93d5F28D9Ec85E40f4cb697BAe".to_string(),
        "0x742d35Cc6634C0532925a3b844Bc454e4438f44e".to_string(),
    ];
    let results = ethereum_wallet::get_balances_for_addresses(&addresses).await?;
    assert_eq!(results.len(), addresses.len());
    for bal in results {
        println!("Address: {}, Balance: {}", bal.address, bal.balance);
        // Balance should not be negative or malformed
        assert!(bal.balance.parse::<f64>().unwrap_or(-1.0) >= 0.0);
    }
    Ok(())
}

// Test error behavior on invalid address in batch, expecting zero balance fallback
#[tokio::test]
async fn test_get_eth_balances_for_addresses_with_invalid_one() -> Result<()> {
    let addresses = vec![
        "0xde0B295669a9FD93d5F28D9Ec85E40f4cb697BAe".to_string(),
        "invalidaddress".to_string(),
    ];
    let results = ethereum_wallet::get_balances_for_addresses(&addresses).await?;
    assert_eq!(results.len(), addresses.len());
    // For invalid address, balance should be "0"
    assert_eq!(results[1].balance, "0");
    Ok(())
}
// =================================================
// TESTS for Base wallet multiple addresses
// =================================================

// Test parallel balance retrieval for multiple valid Base network addresses
#[tokio::test]
async fn test_get_balances_for_multiple_base_addresses() -> Result<()> {
    let addresses = vec![
        "0x1111111111111111111111111111111111111111".to_string(),
        "0x2222222222222222222222222222222222222222".to_string(),
    ];
    let results = base_wallet::get_balances_for_addresses(&addresses).await?;
    assert_eq!(results.len(), addresses.len());
    for bal in results {
        println!("Address: {}, Balance: {}", bal.address, bal.balance);
        // Balance string should parse to non-negative number
        assert!(bal.balance.parse::<f64>().unwrap_or(-1.0) >= 0.0);
    }
    Ok(())
}

// Test that invalid Base address in the batch gracefully returns zero balance fallback
#[tokio::test]
async fn test_get_balances_for_base_addresses_with_invalid_one() -> Result<()> {
    let addresses = vec![
        "0x1111111111111111111111111111111111111111".to_string(),
        "invalidaddress".to_string(),
    ];
    let results = base_wallet::get_balances_for_addresses(&addresses).await?;
    assert_eq!(results.len(), addresses.len());
    // The invalid address should have balance "0" string as fallback
    assert_eq!(results[1].balance, "0");
    Ok(())
}
// =================================================
// TESTS for Arbitrum wallet multiple addresses
// =================================================

#[tokio::test]
async fn test_get_balances_for_multiple_arbitrum_addresses() -> Result<()> {
    let addresses = vec![
        "0x1111111111111111111111111111111111111111".to_string(),
        "0x2222222222222222222222222222222222222222".to_string(),
    ];
    let results = arbitrum_wallet::get_balances_for_addresses(&addresses).await?;
    assert_eq!(results.len(), addresses.len());
    for bal in results {
        println!("Address: {}, Balance: {}", bal.address, bal.balance);
        assert!(bal.balance.parse::<f64>().unwrap_or(-1.0) >= 0.0);
    }
    Ok(())
}

#[tokio::test]
async fn test_get_balances_for_arbitrum_addresses_with_invalid_one() -> Result<()> {
    let addresses = vec![
        "0x1111111111111111111111111111111111111111".to_string(),
        "invalidaddress".to_string(),
    ];
    let results = arbitrum_wallet::get_balances_for_addresses(&addresses).await?;
    assert_eq!(results.len(), addresses.len());
    assert_eq!(results[1].balance, "0");
    Ok(())
}
// =================================================
// TESTS for Polygon wallet multiple addresses
// =================================================

#[tokio::test]
async fn test_get_balances_for_multiple_polygon_addresses_fail() -> Result<()> {
    let addresses = vec![
        "0x1111111111111111111111111111111111111111".to_string(),
        "invalid_address".to_string(), // intentionally invalid address
    ];

    let results = polygon_wallet::get_balances_for_addresses(&addresses).await?;

    // Expect length to match input
    assert_eq!(results.len(), addresses.len());

    // The invalid address should fallback to "0" balance
    assert_eq!(&results[1].balance, "0");
    Ok(())
}

#[tokio::test]
async fn test_get_balances_for_polygon_addresses_with_invalid() -> Result<()> {
    let addresses = vec![
        "0x2222222222222222222222222222222222222222".to_string(),
        "notanaddress".to_string(),
    ];

    let results = polygon_wallet::get_balances_for_addresses(&addresses).await?;

    // Expect length to match input
    assert_eq!(results.len(), addresses.len());

    // Second address should fallback to zero balance
    assert_eq!(&results[1].balance, "0");
    Ok(())
}
