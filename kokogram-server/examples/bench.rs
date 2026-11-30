//! Latency probe: A sends N messages one at a time, we time send -> arrival at B.
//! usage: bench ws://host:port/ws TOKEN_A TOKEN_B CHANNEL_ID N
use kokogram_protocol::{decode, encode, ClientMsg, ServerMsg};
use futures_util::{SinkExt, StreamExt};
use std::time::Instant;
use tokio_tungstenite::tungstenite::Message as T;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (url, ta, tb, cid, n) = (&a[1], &a[2], &a[3], a[4].parse::<i64>().unwrap(), a[5].parse::<usize>().unwrap());
    let (mut sa, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    let (mut sb, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    for (s, t) in [(&mut sa, ta), (&mut sb, tb)] {
        s.send(T::Binary(encode(&ClientMsg::Hello { token: t.clone(), last_seen: i64::MAX }))).await.unwrap();
        s.next().await.unwrap().unwrap();
    }
    let mut lat = Vec::with_capacity(n);
    for i in 0..n {
        let t0 = Instant::now();
        let m = ClientMsg::Send { channel_id: cid, client_id: format!("b{}-{i}", std::process::id()), content: "benchmark message".into(), reply_to: None };
        sa.send(T::Binary(encode(&m))).await.unwrap();
        loop {
            if let T::Binary(b) = sb.next().await.unwrap().unwrap() {
                if matches!(decode::<ServerMsg>(&b).unwrap(), ServerMsg::New { .. }) {
                    break;
                }
            }
        }
        lat.push(t0.elapsed().as_micros() as u64);
        // drain A's ack
        loop {
            if let T::Binary(b) = sa.next().await.unwrap().unwrap() {
                if matches!(decode::<ServerMsg>(&b).unwrap(), ServerMsg::Ack { .. }) {
                    break;
                }
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(210)).await; // stay under the 5 msg/s per-user limit
    }
    lat.sort();
    let p = |q: f64| lat[((lat.len() - 1) as f64 * q) as usize] as f64 / 1000.0;
    println!("n={n} p50={:.2}ms p95={:.2}ms p99={:.2}ms max={:.2}ms", p(0.5), p(0.95), p(0.99), p(1.0));
}
