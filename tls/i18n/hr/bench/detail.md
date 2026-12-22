### Linux x86_64

#### Linux x86_64 · 4 jezgre

Reaktor događaja: io_uring. Jedinica vremena: nanosekunde (ns); omjer ubrzanja = medijana vremena izvođenja konkurentskog proizvoda / medijana vremena izvođenja hio-a.

| Scenario | Najbrža implementacija hio-a | Medijana vremena hio-a | Najbolji konkurentski proizvod | Medijana vremena konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 300,831.9 | tokio-rustls | 74,965.4 | 0.2 |
| tls/handshake_full | hio | 824,231 | tokio-rustls | 820,304 | 1 |
| tls/handshake_resume | hio | 841,012 | tokio-rustls | 857,844.7 | 1 |
| tls/pipe_64k | hio | 28,680,811 | tokio-rustls | 18,065,664 | 0.6 |

#### Linux x86_64 · 8 jezgri

Reaktor događaja: io_uring. Jedinica vremena: nanosekunde (ns); omjer ubrzanja = medijana vremena izvođenja konkurentskog proizvoda / medijana vremena izvođenja hio-a.

| Scenario | Najbrža implementacija hio-a | Medijana vremena hio-a | Najbolji konkurentski proizvod | Medijana vremena konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 59,367.9 | tokio-rustls | 53,666.4 | 0.9 |
| tls/handshake_full | hio | 588,575.8 | tokio-rustls | 525,741.3 | 0.9 |
| tls/handshake_resume | hio | 552,346.1 | tokio-rustls | 518,828.4 | 0.9 |
| tls/pipe_64k | hio | 14,137,817 | tokio-rustls | 12,550,747 | 0.9 |

#### Linux x86_64 · 8 jezgri

Reaktor događaja: io_uring. Jedinica vremena: nanosekunde (ns); omjer ubrzanja = medijana vremena izvođenja konkurentskog proizvoda / medijana vremena izvođenja hio-a.

| Scenario | Najbrža implementacija hio-a | Medijana vremena hio-a | Najbolji konkurentski proizvod | Medijana vremena konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 1,826,294.1 | tokio-rustls | 1,031,290.9 | 0.6 |
| tls/handshake_full | hio | 2,651,273.2 | tokio-rustls | 3,169,863 | 1.2 |
| tls/handshake_resume | hio | 3,137,590.7 | tokio-rustls | 1,867,143.2 | 0.6 |
| tls/pipe_64k | hio | 237,570,449 | tokio-rustls | 37,898,661 | 0.2 |

#### Linux x86_64 · 4 jezgre

Reaktor događaja: io_uring. Jedinica vremena: nanosekunde (ns); omjer ubrzanja = medijana vremena izvođenja konkurentskog proizvoda / medijana vremena izvođenja hio-a.

| Scenario | Najbrža implementacija hio-a | Medijana vremena hio-a | Najbolji konkurentski proizvod | Medijana vremena konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 44,200.6 | tokio-rustls | 50,293.2 | 1.1 |
| tls/handshake_full | hio | 528,252.4 | tokio-rustls | 517,639.5 | 1 |
| tls/handshake_resume | hio | 529,629.6 | tokio-rustls | 543,826 | 1 |
| tls/pipe_64k | hio | 16,205,816 | tokio-rustls | 221,284,843 | 13.7 |

#### Linux x86_64 · 8 jezgri

Reaktor događaja: io_uring. Jedinica vremena: nanosekunde (ns); omjer ubrzanja = medijana vremena izvođenja konkurentskog proizvoda / medijana vremena izvođenja hio-a.

| Scenario | Najbrža implementacija hio-a | Medijana vremena hio-a | Najbolji konkurentski proizvod | Medijana vremena konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 62,466.4 | tokio-rustls | 57,806.5 | 0.9 |
| tls/handshake_full | hio | 575,757.4 | tokio-rustls | 554,717.5 | 1 |
| tls/handshake_resume | hio | 543,162 | tokio-rustls | 525,593.1 | 1 |
| tls/pipe_64k | hio | 13,566,224 | tokio-rustls | 18,188,376 | 1.3 |

### Linux aarch64

#### Linux aarch64 · 6 jezgri

Reaktor događaja: io_uring. Jedinica vremena: nanosekunde (ns); omjer ubrzanja = medijana vremena izvođenja konkurentskog proizvoda / medijana vremena izvođenja hio-a.

| Scenario | Najbrža implementacija hio-a | Medijana vremena hio-a | Najbolji konkurentski proizvod | Medijana vremena konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 968,617.8 | tokio-rustls | 207,488.8 | 0.2 |
| tls/handshake_full | hio | 2,446,906.7 | tokio-rustls | 3,180,460.5 | 1.3 |
| tls/handshake_resume | hio | 2,875,575.2 | tokio-rustls | 2,743,276.6 | 1 |
| tls/pipe_64k | hio | 108,256,536 | tokio-rustls | 30,203,562 | 0.3 |

#### Linux aarch64 · 1 jezgra

Reaktor događaja: epoll. Jedinica vremena: nanosekunde (ns); omjer ubrzanja = medijana vremena izvođenja konkurentskog proizvoda / medijana vremena izvođenja hio-a.

| Scenario | Najbrža implementacija hio-a | Medijana vremena hio-a | Najbolji konkurentski proizvod | Medijana vremena konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 202,434.3 | tokio-rustls | 205,027.9 | 1 |
| tls/handshake_full | hio | 3,319,112.7 | tokio-rustls | 3,218,740.5 | 1 |
| tls/handshake_resume | hio | 3,457,289.8 | tokio-rustls | 3,394,619.4 | 1 |
| tls/pipe_64k | hio | 169,002,291 | tokio-rustls | 115,084,843 | 0.7 |

### macOS aarch64

#### macOS aarch64 · 12 jezgri

Reaktor događaja: kqueue. Jedinica vremena: nanosekunde (ns); omjer ubrzanja = medijana vremena izvođenja konkurentskog proizvoda / medijana vremena izvođenja hio-a.

| Scenario | Najbrža implementacija hio-a | Medijana vremena hio-a | Najbolji konkurentski proizvod | Medijana vremena konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 29,089.8 | tokio-rustls | 30,232.1 | 1 |
| tls/handshake_full | hio | 334,417.3 | tokio-rustls | 304,089.9 | 0.9 |
| tls/handshake_resume | hio | 326,777.5 | tokio-rustls | 296,811.4 | 0.9 |
| tls/pipe_64k | hio | 6,866,000 | tokio-rustls | 6,257,417 | 0.9 |

#### macOS aarch64 · 12 jezgri

Reaktor događaja: kqueue. Jedinica vremena: nanosekunde (ns); omjer ubrzanja = medijana vremena izvođenja konkurentskog proizvoda / medijana vremena izvođenja hio-a.

| Scenario | Najbrža implementacija hio-a | Medijana vremena hio-a | Najbolji konkurentski proizvod | Medijana vremena konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 30,913.5 | tokio-rustls | 30,558.3 | 1 |
| tls/handshake_full | hio | 301,912.1 | - | - | - |
| tls/handshake_resume | hio | 310,829.2 | tokio-rustls | 295,110.4 | 0.9 |
| tls/pipe_64k | hio | 7,469,833 | tokio-rustls | 6,133,292 | 0.8 |

### Windows x86_64

#### Windows x86_64 · 8 jezgri

Reaktor događaja: iocp. Jedinica vremena: nanosekunde (ns); omjer ubrzanja = medijana vremena izvođenja konkurentskog proizvoda / medijana vremena izvođenja hio-a.

| Scenario | Najbrža implementacija hio-a | Medijana vremena hio-a | Najbolji konkurentski proizvod | Medijana vremena konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 42,394.8 | tokio-rustls | 45,804.6 | 1.1 |
| tls/handshake_full | hio | 956,754.3 | tokio-rustls | 15,616,792.4 | 16.3 |
| tls/handshake_resume | hio | 712,101.4 | tokio-rustls | 16,124,998.4 | 22.6 |
| tls/pipe_64k | hio | 13,521,700 | tokio-rustls | 10,465,900 | 0.8 |

### Windows aarch64

#### Windows aarch64 · 8 jezgri

Reaktor događaja: iocp. Jedinica vremena: nanosekunde (ns); omjer ubrzanja = medijana vremena izvođenja konkurentskog proizvoda / medijana vremena izvođenja hio-a.

| Scenario | Najbrža implementacija hio-a | Medijana vremena hio-a | Najbolji konkurentski proizvod | Medijana vremena konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 136,485.2 | tokio-rustls | 148,308.8 | 1.1 |
| tls/handshake_full | hio | 1,309,606.7 | tokio-rustls | 1,323,065.7 | 1 |
| tls/handshake_resume | hio | 1,311,208.6 | tokio-rustls | 1,322,605.3 | 1 |
| tls/pipe_64k | hio | 82,473,600 | tokio-rustls | 72,170,800 | 0.9 |
