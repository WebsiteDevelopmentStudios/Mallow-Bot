use serenity::gateway::{ActivityData, ShardMessenger};
use serenity::model::user::OnlineStatus;
use std::time::Duration;
use tokio::time::interval;

pub fn spawn_status_rotation(shard: ShardMessenger) {
    tokio::spawn(async move {
        let mut ticker = interval(Duration::from_secs(45));
        let mut index = 0usize;
        loop {
            ticker.tick().await;
            let statuses = std::fs::read_to_string("status's.txt").unwrap_or_else(|_| "Watching the days until Halloween".into())
                .lines().map(str::trim).filter(|line| !line.is_empty()).map(|line| line.chars().take(128).collect::<String>()).take(100).collect::<Vec<_>>();
            if statuses.is_empty() { continue; }
            shard.set_presence(Some(ActivityData::custom(statuses[index % statuses.len()].clone())), OnlineStatus::Online);
            index = index.wrapping_add(1);
        }
    });
}


/// Keeps the MCXboxBroadcast Render service awake for 45 minutes per hour,
/// then leaves it untouched for 15 minutes so Render Free can spin it down.
pub fn spawn_mcxboxbroadcast_keepalive() {
    tokio::spawn(async move {
        use std::time::Instant;
        use tracing::{info, warn};

        let raw_url = match std::env::var("MCXBROADCAST_URL") {
            Ok(value) if !value.trim().is_empty() => value.trim().to_string(),
            _ => {
                info!("MCXboxBroadcast keep-alive disabled (MCXBROADCAST_URL is not set)");
                return;
            }
        };

        let health_url = if raw_url.trim_end_matches('/').ends_with("/health") {
            raw_url
        } else {
            format!("{}/health", raw_url.trim_end_matches('/'))
        };
        let interval_secs = std::env::var("MCXBROADCAST_PING_INTERVAL")
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .filter(|value| *value >= 60)
            .unwrap_or(300);
        let ping_interval = Duration::from_secs(interval_secs);
        let active_window = Duration::from_secs(45 * 60);
        let sleep_window = Duration::from_secs(15 * 60);

        let client = match reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .user_agent("Mallow-Bot-MCXboxBroadcast-KeepAlive")
            .build()
        {
            Ok(client) => client,
            Err(error) => {
                warn!(%error, "Could not create MCXboxBroadcast keep-alive client");
                return;
            }
        };

        info!(url = %health_url, interval_secs, "MCXboxBroadcast keep-alive started: 45 minutes on, 15 minutes off");
        loop {
            let cycle_started = Instant::now();
            loop {
                let elapsed = cycle_started.elapsed();
                if elapsed >= active_window {
                    break;
                }

                match client.get(&health_url).send().await {
                    Ok(response) if response.status().is_success() => {
                        info!(status = %response.status(), "MCXboxBroadcast keep-alive ping succeeded");
                    }
                    Ok(response) => {
                        warn!(status = %response.status(), "MCXboxBroadcast keep-alive returned a non-success status");
                    }
                    Err(error) => {
                        warn!(%error, "MCXboxBroadcast keep-alive ping failed");
                    }
                }

                let elapsed = cycle_started.elapsed();
                if elapsed >= active_window { break; }
                tokio::time::sleep(ping_interval.min(active_window - elapsed)).await;
            }

            info!("MCXboxBroadcast keep-alive paused for 15 minutes");
            tokio::time::sleep(sleep_window).await;
        }
    });
}
