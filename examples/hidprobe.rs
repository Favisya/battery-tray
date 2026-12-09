//! Dev tool: list HID collections of a vendor and optionally send a report.
//!   cargo run --example hidprobe -- list 0b05
//!   cargo run --example hidprobe -- send 0b05 1afa <usage_page hex> cc,12,07   (output report, then read)
//!   cargo run --example hidprobe -- listen 0b05 1afa <usage_page hex> <seconds>

use hidapi::HidApi;
use std::time::{Duration, Instant};

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect::<Vec<_>>().join(" ")
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let api = HidApi::new().unwrap();
    let vid = u16::from_str_radix(&a[1], 16).unwrap();
    match a[0].as_str() {
        "list" => {
            for d in api.device_list().filter(|d| d.vendor_id() == vid) {
                print!(
                    "{:04x}:{:04x} if={} up={:04x} u={:04x} {:?} ",
                    d.vendor_id(), d.product_id(), d.interface_number(), d.usage_page(), d.usage(), d.product_string()
                );
                match api.open_path(d.path()) {
                    Ok(dev) => {
                        let mut buf = [0u8; 4096];
                        match dev.get_report_descriptor(&mut buf) {
                            Ok(n) => println!("desc[{n}]: {}", hex(&buf[..n])),
                            Err(e) => println!("desc err {e}"),
                        }
                    }
                    Err(e) => println!("open err {e}"),
                }
            }
        }
        "send" | "listen" => {
            let pid = u16::from_str_radix(&a[2], 16).unwrap();
            let up = u16::from_str_radix(&a[3], 16).unwrap();
            let d = api
                .device_list()
                .find(|d| d.vendor_id() == vid && d.product_id() == pid && d.usage_page() == up)
                .expect("no such collection");
            let dev = api.open_path(d.path()).unwrap();
            let secs = if a[0] == "send" {
                let mut req: Vec<u8> = a[4].split(',').map(|x| u8::from_str_radix(x, 16).unwrap()).collect();
                req.resize(64, 0);
                println!("write -> {:?}", dev.write(&req));
                2
            } else {
                a[4].parse().unwrap()
            };
            let end = Instant::now() + Duration::from_secs(secs);
            while Instant::now() < end {
                let mut buf = [0u8; 64];
                match dev.read_timeout(&mut buf, 200) {
                    Ok(0) => {}
                    Ok(n) => println!("read[{n}]: {}", hex(&buf[..n])),
                    Err(e) => {
                        println!("read err {e}");
                        break;
                    }
                }
            }
        }
        // razer 1532 <pid>: Razer battery query (class 07 id 80) on every collection.
        "razer" => {
            let pid = u16::from_str_radix(&a[2], 16).unwrap();
            for d in api.device_list().filter(|d| d.vendor_id() == vid && d.product_id() == pid) {
                print!("if={} up={:04x} u={:04x}: ", d.interface_number(), d.usage_page(), d.usage());
                let dev = match api.open_path(d.path()) {
                    Ok(x) => x,
                    Err(e) => { println!("open err {e}"); continue; }
                };
                for tid in [0x1fu8, 0x3f, 0xff] {
                    let mut req = [0u8; 91];
                    req[2] = tid;
                    req[6] = 0x02;
                    req[7] = 0x07;
                    req[8] = 0x80;
                    req[89] = req[3..89].iter().fold(0, |a, b| a ^ b);
                    if let Err(e) = dev.send_feature_report(&req) {
                        print!("tid {tid:02x} send err {e}; ");
                        continue;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                    let mut resp = [0u8; 91];
                    match dev.get_feature_report(&mut resp) {
                        Ok(n) => print!("tid {tid:02x} [{n}] {}; ", hex(&resp[..12])),
                        Err(e) => print!("tid {tid:02x} get err {e}; "),
                    }
                }
                println!();
            }
        }
        _ => {}
    }
}
