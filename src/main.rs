use chrono::Utc;
use colored::*;
use serde::{Deserialize, Serialize};
use std::env;
use std::time::{Duration, Instant};
use tokio::time::sleep;

#[derive(Serialize)]
struct RpcRequest {
    jsonrpc: String,
    id: u64,
    method: String,
    params: Vec<serde_json::Value>,
}

#[derive(Deserialize, Debug)]
struct RpcResponse {
    jsonrpc: String,
    id: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<serde_json::Value>,
}

#[derive(Debug)]
struct RequestMetrics {
    success: bool,
    latency_ms: u128,
    error_message: Option<String>,
}

#[derive(Debug)]
struct EndpointStats {
    endpoint_name: String,
    total_requests: usize,
    successful_requests: usize,
    failed_requests: usize,
    total_time_ms: u128,
    avg_latency_ms: f64,
    min_latency_ms: u128,
    max_latency_ms: u128,
    p50_latency_ms: u128,
    p95_latency_ms: u128,
    p99_latency_ms: u128,
    success_rate: f64,
}

async fn make_rpc_request(
    client: &reqwest::Client,
    endpoint: &str,
    request_id: u64,
) -> RequestMetrics {
    let request = RpcRequest {
        jsonrpc: "2.0".to_string(),
        id: request_id,
        method: "getBlockHeight".to_string(),
        params: vec![],
    };

    let start = Instant::now();

    match client
        .post(endpoint)
        .json(&request)
        .timeout(Duration::from_secs(5))
        .send()
        .await
    {
        Ok(response) => {
            let latency = start.elapsed().as_millis();

            match response.json::<RpcResponse>().await {
                Ok(rpc_response) => {
                    if rpc_response.error.is_some() {
                        RequestMetrics {
                            success: false,
                            latency_ms: latency,
                            error_message: Some(format!("RPC Error: {:?}", rpc_response.error)),
                        }
                    } else {
                        RequestMetrics {
                            success: true,
                            latency_ms: latency,
                            error_message: None,
                        }
                    }
                }
                Err(e) => RequestMetrics {
                    success: false,
                    latency_ms: latency,
                    error_message: Some(format!("JSON parse error: {}", e)),
                },
            }
        }
        Err(e) => RequestMetrics {
            success: false,
            latency_ms: start.elapsed().as_millis(),
            error_message: Some(format!("Request error: {}", e)),
        },
    }
}

async fn benchmark_endpoint(
    endpoint: &str,
    endpoint_name: &str,
    num_requests: usize,
    rate_limit_per_sec: f64,
) -> EndpointStats {
    println!(
        "\n{} {}...",
        "Benchmarking".cyan().bold(),
        endpoint_name.yellow().bold(),
    );

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap();

    let delay_between_requests = Duration::from_millis((1000.0 / rate_limit_per_sec) as u64);
    let mut metrics: Vec<RequestMetrics> = Vec::new();
    let overall_start = Instant::now();

    for i in 0..num_requests {
        let metric = make_rpc_request(&client, endpoint, i as u64).await;

        if !metric.success {
            if let Some(ref err) = metric.error_message {
                println!("  {} Request {}: {}", "✗".red(), i + 1, err);
            }
        }

        metrics.push(metric);

        if i < num_requests - 1 {
            sleep(delay_between_requests).await;
        }

        if (i + 1) % 100 == 0 {
            let completed = i + 1;
            let success_count = metrics.iter().filter(|m| m.success).count();
            println!(
                "  Progress: {}/{} ({:.1}% success)",
                completed,
                num_requests,
                (success_count as f64 / completed as f64) * 100.0
            );
        }
    }

    let total_time = overall_start.elapsed().as_millis();

    // statistics
    let successful_requests = metrics.iter().filter(|m| m.success).count();
    let failed_requests = metrics.len() - successful_requests;

    let mut latencies: Vec<u128> = metrics.iter().map(|m| m.latency_ms).collect();
    latencies.sort();

    let avg_latency = if !latencies.is_empty() {
        latencies.iter().sum::<u128>() as f64 / latencies.len() as f64
    } else {
        0.0
    };

    let min_latency = *latencies.first().unwrap_or(&0);
    let max_latency = *latencies.last().unwrap_or(&0);

    let p50_latency = if !latencies.is_empty() {
        latencies[latencies.len() * 50 / 100]
    } else {
        0
    };

    let p95_latency = if !latencies.is_empty() {
        latencies[latencies.len() * 95 / 100]
    } else {
        0
    };

    let p99_latency = if !latencies.is_empty() {
        latencies[latencies.len() * 99 / 100]
    } else {
        0
    };

    let success_rate = (successful_requests as f64 / num_requests as f64) * 100.0;

    EndpointStats {
        endpoint_name: endpoint_name.to_string(),
        total_requests: num_requests,
        successful_requests,
        failed_requests,
        total_time_ms: total_time,
        avg_latency_ms: avg_latency,
        min_latency_ms: min_latency,
        max_latency_ms: max_latency,
        p50_latency_ms: p50_latency,
        p95_latency_ms: p95_latency,
        p99_latency_ms: p99_latency,
        success_rate,
    }
}

fn print_stats(stats: &EndpointStats) {
    println!("\n{}", "═".repeat(70).blue());
    println!(
        "{}: {}",
        "Endpoint".bold(),
        stats.endpoint_name.yellow().bold()
    );
    println!("{}", "═".repeat(70).blue());

    println!("{}: {}", "Total Requests".bold(), stats.total_requests);
    println!(
        "{}: {} ({:.2}%)",
        "Successful".bold().green(),
        stats.successful_requests,
        stats.success_rate
    );
    println!(
        "{}: {} ({:.2}%)",
        "Failed".bold().red(),
        stats.failed_requests,
        100.0 - stats.success_rate
    );
    println!(
        "{}: {:.2}s",
        "Total Time".bold(),
        stats.total_time_ms as f64 / 1000.0
    );

    println!("\n{}", "Latency Statistics:".bold().cyan());
    println!("  Average: {:.2}ms", stats.avg_latency_ms);
    println!("  Minimum: {}ms", stats.min_latency_ms);
    println!("  Maximum: {}ms", stats.max_latency_ms);
    println!("  P50 (median): {}ms", stats.p50_latency_ms);
    println!("  P95: {}ms", stats.p95_latency_ms);
    println!("  P99: {}ms", stats.p99_latency_ms);
}

fn print_comparison(all_stats: &[EndpointStats]) {
    println!(
        "\n\n{}",
        "╔════════════════════════════════════════════════════════════════════╗"
            .bold()
            .blue()
    );
    println!(
        "{}",
        "║                      BENCHMARK COMPARISON                          ║"
            .bold()
            .blue()
    );
    println!(
        "{}",
        "╚════════════════════════════════════════════════════════════════════╝"
            .bold()
            .blue()
    );

    println!(
        "\n{:<20} {:>12} {:>12} {:>12} {:>12}",
        "Endpoint".bold(),
        "Success Rate".bold(),
        "Avg Latency".bold(),
        "P95 Latency".bold(),
        "P99 Latency".bold()
    );
    println!("{}", "─".repeat(70));

    for stat in all_stats {
        let success_color = if stat.success_rate >= 99.0 {
            "green"
        } else if stat.success_rate >= 95.0 {
            "yellow"
        } else {
            "red"
        };

        println!(
            "{:<20} {:>11.2}% {:>11.2}ms {:>11}ms {:>11}ms",
            stat.endpoint_name.color(success_color),
            stat.success_rate,
            stat.avg_latency_ms,
            stat.p95_latency_ms,
            stat.p99_latency_ms
        );
    }

    // Find best performers
    let best_success_rate = all_stats
        .iter()
        .max_by(|a, b| a.success_rate.partial_cmp(&b.success_rate).unwrap())
        .unwrap();

    let best_avg_latency = all_stats
        .iter()
        .min_by(|a, b| a.avg_latency_ms.partial_cmp(&b.avg_latency_ms).unwrap())
        .unwrap();

    println!("\n{}", "Winner Summary:".bold().green());
    println!(
        "  🏆 Best Success Rate: {} ({:.2}%)",
        best_success_rate.endpoint_name.green().bold(),
        best_success_rate.success_rate
    );
    println!(
        "  🏆 Best Avg Latency: {} ({:.2}ms)",
        best_avg_latency.endpoint_name.green().bold(),
        best_avg_latency.avg_latency_ms
    );
}

#[tokio::main]
async fn main() {
    println!(
        "\n{}",
        "╔════════════════════════════════════════════════════════════════════╗"
            .bold()
            .cyan()
    );
    println!(
        "{}",
        "║              Solana RPC Endpoint Benchmark Tool                    ║"
            .bold()
            .cyan()
    );
    println!(
        "{}",
        "╚════════════════════════════════════════════════════════════════════╝"
            .bold()
            .cyan()
    );
    println!("\nConfiguration:");
    println!("  • Total requests per endpoint: 1000");
    println!("  • Rate limit: 10 requests/sec");
    println!("  • RPC Method: getBlockHeight");
    println!(
        "  • Start time: {}\n",
        Utc::now().format("%Y-%m-%d %H:%M:%S UTC")
    );

    dotenv::dotenv().ok();

    let quicknode_rpc_url =
        env::var("QUICKNODE_RPC_URL").expect("QUICKNODE_RPC_URL must be set in .env file");
    let helius_key = env::var("HELIUS_API_KEY").expect("HELIUS_API_KEY must be set in .env file");

    let endpoints = vec![
        (quicknode_rpc_url, "QuickNode"),
        (
            format!("https://mainnet.helius-rpc.com/?api-key={}", helius_key),
            "Helius",
        ),
        ("https://rpc.whistle.ninja/rpc".to_string(), "Whistle"),
    ];

    let num_requests = 10;
    let rate_limit = 10.0;

    let mut all_stats = Vec::new();

    for (endpoint, name) in endpoints {
        let stats = benchmark_endpoint(&endpoint, name, num_requests, rate_limit).await;
        print_stats(&stats);
        all_stats.push(stats);
    }

    print_comparison(&all_stats);

    println!("\n{}", "Benchmark completed!".green().bold());
    println!("End time: {}", Utc::now().format("%Y-%m-%d %H:%M:%S UTC"));
}
