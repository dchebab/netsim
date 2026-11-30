// Import robustness: malformed / hostile share codes must return Err or a Sim, never panic or hang.
use netsim::compact;
use std::panic::{catch_unwind, AssertUnwindSafe};
fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let cases = [
        "", "garbage", "D0 r R1\nL 0 Gi0/0 0 Gi0/0\n", "D0 r R1\nD0 r R1\n", "D1 r R1\nL 0 Gi0/0 1 Gi0/0\n",
        "D0 p P1\nhostname x\nint g0/0\nip address 1.1.1.1 255.255.255.0\n", "D0 p P1\nH 999.1.1.1/99 1.1.1.1\n", "H dhcp\n",
        "D0 r R1\nL 0 Gi0/0 0 Gi0/1\nL 0 Gi0/1 0 Gi0/0\n", "D0 r R1\nL 0 Gi0/0 5 Gi0/0\n", "D0 r R1\nL 0 zz 0 yy\n",
        "D4294967295 r R1\n", "D99999999 r R1\n", "D0 r\n", "D0\n", "D x r R\n", "D0 q R\n", "S\nE\n", "W\n", "E\n",
        "D0 r R1\nS\nhostname Q\nint g0/0\n", "D0 s S1\nS\nvlan 10\nname A\nE\nW\n",
        "D0 r R1\nint g0/0.99999\n", "D0 r R1\ninterface range g0/0 - 99\nno shut\n", "D0 s S1\nvlan 4094\nvlan 1-4094\n",
        "D0 r R1\nip route 0.0.0.0 0.0.0.0 1.1.1.1 999\naccess-list 100 permit tcp any any eq 99999\n",
        "D0 r R1\nbanner motd #\n", "D1001 r R1\n", "D0 s S1\nvlan 1-4094,1-4094,1-4094,1-4094,1-4094,1-4094,1-4094,1-4094,1-4094,1-4094,1-4094,1-4094,1-4094,1-4094,1-4094,1-4094,1-4094,1-4094,1-4094,1-4094,1-4094,1-4094,1-4094,1-4094,1-4094,1-4094,1-4094,1-4094,1-4094,1-4094\n", "D0 r R1\nbanner motd ^C\nabc\n", "D0 r R1\nline vty 0 99\n", "D0 r R1\nline vty 15 0\n",
        "D0 s S1\nspanning-tree vlan 1-4094 priority 4096\n", "D0 l M1\nint vlan 4094\nip address 1.1.1.1 255.255.255.0\nip routing\n",
        "\u{1}\u{2}\u{7f}D0 r R1\n", "D0 r \u{e000}\u{e001}\n", "D0 r R1\nusername\nenable secret\nenable secret 5\nhostname\n",
        "D0 r R1\nip dhcp pool\nip dhcp pool A\nnetwork 1.1.1.1 255.255.255.255\nnetwork 0.0.0.0 0.0.0.0\n",
    ];
    for (i, c) in cases.iter().enumerate() {
        let r = catch_unwind(AssertUnwindSafe(|| {
            let t0 = std::time::Instant::now();
            let r = compact::import(c);
            (r.is_ok(), t0.elapsed().as_millis())
        }));
        match r { Ok((ok, ms)) => println!("case {} ok={} {}ms", i, ok, ms), Err(_) => println!("case {} PANIC: {:?}", i, c) }
    }
}
