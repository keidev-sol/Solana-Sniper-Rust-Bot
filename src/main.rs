mod processors;

use {
    carbon_core::{
        error::CarbonResult,
        pipeline::{Pipeline, ShutdownStrategy},
    },
    carbon_log_metrics::LogMetrics,
    carbon_pump_swap_decoder::PumpSwapDecoder,
    carbon_pumpfun_decoder::PumpfunDecoder,
    carbon_raydium_amm_v4_decoder::RaydiumAmmV4Decoder,
    carbon_raydium_clmm_decoder::RaydiumClmmDecoder,
    carbon_raydium_cpmm_decoder::RaydiumCpmmDecoder,
    carbon_raydium_launchpad_decoder::RaydiumLaunchpadDecoder,
    carbon_yellowstone_grpc_datasource::{
        YellowstoneGrpcClientConfig, YellowstoneGrpcGeyserClient,
    },
    sniper_bot::{
        config::{PUBKEY, RPC_CLIENT},
        utils::blockhash::recent_blockhash_handler,
    },
    processors::{
        PumpSwapProcess, PumpfunProcess, RaydiumV4Process, RayClmmProcess, RayCpmmProcess, RayLaunchPadProcess
    },
    std::{
        collections::{HashMap, HashSet},
        env,
        sync::Arc,
    },
    tokio::{sync::RwLock, task},
    yellowstone_grpc_proto::geyser::{CommitmentLevel, SubscribeRequestFilterTransactions},
};

#[tokio::main]
pub async fn main() -> CarbonResult<()> {
    env_logger::init();
    dotenv::dotenv().ok();

    task::spawn({
        async move {
            loop {
                recent_blockhash_handler(RPC_CLIENT.clone()).await;
            }
        }
    });

   

    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("Can't set crypto provider to aws_lc_rs");

    let transaction_filter = SubscribeRequestFilterTransactions {
        vote: Some(false),
        failed: Some(false),
        account_include: vec![],
        account_exclude: vec![],
        account_required: vec![],
        signature: None,
    };

    println!("Using payer: {}", *PUBKEY);

    let mut local_grpc_url = env::var("LOCAL_GRPC_URL").unwrap_or_default();
    
    // Replace 127.0.0.1 with localhost for better Docker compatibility
    // if local_grpc_url.contains("127.0.0.1") {
    //     local_grpc_url = local_grpc_url.replace("127.0.0.1", "localhost");
    // }
    
    if !local_grpc_url.is_empty() {
        println!("Connecting to gRPC endpoint: {}", local_grpc_url);
    } else {
        eprintln!("WARNING: LOCAL_GRPC_URL is not set or is empty!");
    }
    println!("RPC_ENDPOINT: {}", env::var("RPC_ENDPOINT").unwrap_or_else(|_| "NOT SET".to_string()));

    let mut transaction_filters: HashMap<String, SubscribeRequestFilterTransactions> =
        HashMap::new();
    transaction_filters.insert(
        "jupiter_swap_transaction_filter".to_string(),
        transaction_filter,
    );

    let local_grpc = YellowstoneGrpcGeyserClient::new(
        local_grpc_url,
        env::var("GRPC_TOKEN").ok(),
        Some(CommitmentLevel::Processed),
        HashMap::new(),
        transaction_filters,
        Default::default(),
        Arc::new(RwLock::new(HashSet::new())),
        YellowstoneGrpcClientConfig::default(),
    );

    println!("Starting sniper bot...");

    Pipeline::builder()
        .datasource(local_grpc)
        .metrics(Arc::new(LogMetrics::new()))
        .metrics_flush_interval(3)
        // .instruction(PumpfunDecoder, PumpfunProcess)
        .instruction(PumpSwapDecoder, PumpSwapProcess)
        // .instruction(RaydiumAmmV4Decoder, RaydiumV4Process)
        // .instruction(RaydiumClmmDecoder, RayClmmProcess)
        // .instruction(RaydiumCpmmDecoder, RayCpmmProcess)
        // .instruction(RaydiumLaunchpadDecoder, RayLaunchPadProcess)
        .shutdown_strategy(ShutdownStrategy::Immediate)
        .build()?
        .run()
        .await?;

    println!("Copy trading monitor has stopped.");

    Ok(())
}
