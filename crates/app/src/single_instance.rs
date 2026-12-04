//! 单实例保护。
//!
//! 桌面监控必须只有一个采集进程，重复启动的第二个实例只负责把已有实例的窗口唤起来。
//! 实现用本机回环 TCP 做 IPC：
//! - 端口由数据目录路径 hash 得到，同一份数据固定同一个端口；
//! - 先以客户端身份 connect + `ping` 握手，收到 `pong` 说明已有实例；
//! - 没有响应则自己 bind 当主实例，后台线程 accept 后续实例发来的 `show`。
//!
//! 不用 Unix socket 是为了同一套代码覆盖 Windows。

use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::time::Duration;

use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver};

const HANDSHAKE_TIMEOUT: Duration = Duration::from_millis(400);

pub enum Claim {
    /// 当前进程是唯一实例，收到第二个实例的唤起请求时通过这个 channel 通知界面
    Primary(UnboundedReceiver<()>),
    /// 已有实例在跑，并且已经请求它显示窗口；当前进程应立即退出
    AlreadyRunning,
    /// 端口被别的程序占用等情况，判断不了；按主实例继续启动
    Unavailable,
}

pub fn claim(data_dir: &Path) -> Claim {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port_for(data_dir)));

    match TcpStream::connect_timeout(&addr, HANDSHAKE_TIMEOUT) {
        Ok(mut stream) => {
            let _ = stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT));
            let _ = stream.set_write_timeout(Some(HANDSHAKE_TIMEOUT));

            // 先确认对端确实是 Desktop Monitor，避免端口被别的程序占用时误判
            if stream.write_all(b"ping\n").is_err() || stream.flush().is_err() {
                return Claim::Unavailable;
            }

            let mut reader = BufReader::new(stream.try_clone().expect("克隆连接失败"));
            let mut line = String::new();
            if reader.read_line(&mut line).is_err() || line.trim() != "pong" {
                return Claim::Unavailable;
            }

            // 握手成功：请已有实例把窗口拉起来，然后自己退出
            let _ = stream.write_all(b"show\n");
            let _ = stream.flush();
            Claim::AlreadyRunning
        }
        Err(_) => match TcpListener::bind(addr) {
            Ok(listener) => Claim::Primary(spawn_listener(listener)),
            Err(_) => Claim::Unavailable,
        },
    }
}

fn spawn_listener(listener: TcpListener) -> UnboundedReceiver<()> {
    let (tx, rx) = unbounded_channel();

    let spawned = std::thread::Builder::new()
        .name("dm-single-instance".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                // 同一连接上会先 ping 再 show，需要持续读到对端关闭
                let mut reader = BufReader::new(stream);
                loop {
                    let mut line = String::new();
                    let read = match reader.read_line(&mut line) {
                        Ok(read) => read,
                        Err(_) => break,
                    };
                    if read == 0 {
                        break;
                    }

                    match line.trim() {
                        "ping" => {
                            let mut stream = reader.get_ref();
                            let _ = stream.write_all(b"pong\n");
                            let _ = stream.flush();
                        }
                        "show" => {
                            if tx.send(()).is_err() {
                                return;
                            }
                        }
                        _ => {}
                    }
                }
            }
        });

    if spawned.is_err() {
        // 线程起不来就放弃唤醒能力，主实例照常运行
        return rx;
    }

    rx
}

/// 由数据目录路径算一个稳定的端口（41000..49000）。
fn port_for(data_dir: &Path) -> u16 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in data_dir.to_string_lossy().as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    41000 + (hash % 8000) as u16
}
