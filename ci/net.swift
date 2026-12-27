// Calls into the local network, like the list of nearby computers does.
import Foundation

let s = socket(AF_INET, SOCK_DGRAM, 0)
var yes: Int32 = 1
setsockopt(s, SOL_SOCKET, SO_BROADCAST, &yes, socklen_t(MemoryLayout<Int32>.size))
var to = sockaddr_in()
to.sin_len = UInt8(MemoryLayout<sockaddr_in>.size); to.sin_family = sa_family_t(AF_INET)
to.sin_port = in_port_t(52158).bigEndian; to.sin_addr.s_addr = INADDR_BROADCAST
let word = Array("hello".utf8)
for round in 1...20 {
    let n = withUnsafePointer(to: &to) { $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { sendto(s, word, word.count, 0, $0, socklen_t(MemoryLayout<sockaddr_in>.size)) } }
    print("call \(round): \(n) \(n < 0 ? String(cString: strerror(errno)) : "")"); fflush(stdout)
    sleep(2)
}