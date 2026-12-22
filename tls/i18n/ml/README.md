# hio_tls

hio-യുടെ TLS പാളി. ഇത് [rustls](https://docs.rs/rustls)-ന്റെ ബഫർരഹിത സ്റ്റേറ്റ് മെഷീൻ നേരിട്ട് ഡ്രൈവ് ചെയ്യുകയും ഏതൊരു `AsyncReadRentVec + AsyncWriteRentVec` സ്ട്രീമിന് മുകളിലും പ്രവർത്തിക്കുകയും ചെയ്യുന്നു; ഇനി ഓരോ കണക്ഷനിനും 16 KB അയച്ചുപറയൽ-ഏറ്റെടുക്കൽ ബഫർ സ്ഥിരമായി നിലനിർത്തേണ്ടില്ല.

ക്രിപ്ടോടെക്സ്റ്റ് ഒരു ബഫർ പൂൽ ബ്ലോക്കിൽ വായന ചെയ്ത ശേഷം rustls-ന് ആ സ്ഥാനത്ത് തന്നെ കൈമാറുന്നു; ഡിക്രിപ്റ്റ് ചെയ്ത പ്ലെയിൻടെക്സ്റ്റ് വിളിച്ചവരുടെ ബഫറിലേക്ക് നേരിട്ട് എഴുതപ്പെടുന്നു; ബ്ലോക്ക് ഉപയോഗിച്ച് തീർന്നാൽ ഉടൻ പൂലിലേക്ക് തിരിച്ച് കൈമാറുന്നു. അവധി കീപ്പാലൈവ് കണക്ഷനുകൾ ഏതെങ്കിലും ബഫർ ബ്ലോക്കും കൈക്കലാക്കുന്നില്ല; യൂസർ-മോഡ് സ്റ്റേറ്റ് മെഷീൻ ഏകദേശം 1.2 KB.

ഡിഫോൾട്ടായി ഫീച്ചർ സജീവമല്ല. Linux-ൽ `ktls` സജീവമാക്കിയാൽ, ഹാൻഡ്‌ഷേക്ക് പൂർത്തിയായ ഉടൻ അയച്ചുപറയൽ-ഏറ്റെടുക്കൽ കീകൾ കേർണലിന് കൈമാറുന്നു: റെക്കോർഡ് സംരക്ഷണം സോക്കറ്റിലേക്ക് മാറ്റപ്പെടുകയും യൂസർ-സ്പേസ് TLS മെമ്മറി 0 ആയി കുറയുകയും ചെയ്യുന്നു; `send_file` പോലുള്ള സീറോ-കോപ്പി അയച്ചുപറയലുകൾ എൻക്രിപ്റ്റ് ചെയ്ത കണക്ഷനിൽ നേരിട്ട് പ്രവർത്തിക്കാൻ സാധിക്കും. `ktls_compiled()` കേർണൽ പരിശോധിക്കാതെ, നിലവിലെ ബിൽഡിന് ഈ കഴിവുണ്ടോ എന്ന് കംപൈൽ സമയത്ത് റിപ്പോർട്ട് ചെയ്യുന്നു.

## പ്രകടന മൂല്യനിർണയം

${ ./bench.md }

## പ്രധാന സവിശേഷതകൾ

- ബഫർലെസ് സ്റ്റേറ്റ് മെഷീൻ: കണക്ഷൻ rustls-ന്റെ അവസ്ഥയും കീ ടേബിളും മാത്രം നിലനിർത്തുന്നു; വികസിക്കാവുന്ന റെക്കോർഡ് ഡബിൾ ബഫറുകളില്ല.
- അവധി സമയത്ത് പൂർണ്ണ ഷൂങ്കം: ക്രിപ്ടോടെക്സ്റ്റ് വിൻഡോ (`rx_buf`) ആയും പരിഗണിക്കപ്പെടുന്ന പ്ലെയിൻടെക്സ്റ്റ് (`PlainBuf`) ആയും രണ്ട് സ്വതന്ത്ര ആവശ്യത്തിനു തന്നെ അനുവദിക്കുന്ന ബ്ലോക്കുകളാണ്; ഓരോന്നും ഖലിമാക്കിയോ അവധിയിലാണോ ആയി ഉടൻ `BufPool`-ലേക്ക് തിരിച്ച് കൈമാറുന്നു, `live_block_cnt` 0-ൽ തിരിച്ചു; ക്രിപ്ടോടെക്സ്റ്റ് വിൻഡോ 4 KB മുതൽ ആവശ്യത്തിനു വളരുന്നു.
- രേഖാതല സ്‌ട്രീമിംഗ് വായനയും എഴുത്തും: ഒരു വായന ഒരു രേഖ മാത്രം പ്രോസസ്സ് ചെയ്യുന്നു; വലിയ ബഫർ എഴുത്തുകൾ സ്വയം ഒന്നിലധികം രേഖകളായി വിഭജിപ്പിക്കപ്പെടുകയും, ഒരൊറ്റ വിളിയിൽ ഏറ്റവും 64 KB വരെ ബാച്ചായി അയയ്ക്കുകയും ചെയ്യുന്നു. ബാച്ച് ചെയ്ത സിഫ്റ്റ് ടെക്സ്റ്റ് ഒരൊറ്റ പൂൾ ബ്ലോക്ക് ആയി ഒരൊറ്റ `write_all` വഴി പുറത്തേക്ക് എഴുതപ്പെടുന്നു; ചെറിയ ബഫറിന്റെ ശേഷിക്കുന്ന പ്ലെയിൻ ടെക്സ്റ്റ് അടുത്ത വായനയ്ക്കായി താൽക്കാലികമായി സൂക്ഷിക്കപ്പെടുന്നു; സ്‌ടേജിംഗ് വിൻഡോയും നിറഞ്ഞിരിക്കുമ്പോൾ, rustls-ൽ ഇതിനകം ഡീക്രിപ്റ്റ് ചെയ്ത രേഖകളും അടുത്ത വായനയ്ക്കായി അതുപോലെ നിലകൊള്ളുകയും, പകരം ട്രാൻസ്മിഷനിന് കാത്തിരിക്കുന്നതല്ല.
- ശുഭ്ര പാർഷ്യൽ ഷട്ട്ഡൗൺ: യൂസർ-മോഡ് പാത്തിന്റെ `shutdown` ആദ്യം `close_notify` ഏടുക്കി തുടർന്ന് അടിത്തറ എഴുത്ത് ദിശ അടച്ചു; എതിർവശം അടച്ചാൽ വായന 0 തിരിച്ച് നൽകുന്നു, ട്രങ്കേറ്റം ആണെങ്കിൽ `UnexpectedEof` റിപ്പോർട്ട് ചെയ്യുന്നു.
- കേർണൽ അൺലോഡിംഗ്: `ktls` ഫീച്ചർ ഉപയോഗിക്കുമ്പോൾ ട്രാൻസ്മിറ്റിലെ `AsKtlsFd` `ktls_supported()`-ഉം നേറ്റ് ഡിസ്ക്രിപ്റ്ററും റിപ്പോർട്ട് ചെയ്യുന്നു. ഹാൻഡ്‌ഷേക്ക് പൂർത്തിയായി ശേഷിക്കുന്ന ഡാറ്റയില്ലെങ്കിൽ, കീകൾ ഡ്രൈവറിലെ `install_ktls`-ന് കൈമാറി kTLS ഇൻസ്റ്റാൾ ചെയ്യുന്നു. ട്രാൻസ്മിറ്റോ കേർണലോ പിന്തുണയ്ക്കുന്നില്ലെങ്കിൽ തടസ്സമില്ലാതെ യൂസർ-സ്പേസിൽ തുടരും. ഈ ക്രേറ്റ് നേരിട്ട് `hio_linux_sys`-നെ ആശ്രയിക്കുന്നില്ല.
- ട്രാൻസ്പറൻസ് മായും സീറോ-കപ്ലിംഗും: `TlsStream` `AsDriverSock` ഫോർവേർഡ് ചെയ്യുന്നതിനാൽ `hio_fs::send_file` നേരിട്ട് TLS സ്ട്രീമിൽ എഴുതാനാകും; ഈ ക്രേറ്റ് ഐഡിൾ ബാച്ച് ലിസ്നിംഗ് ഫീച്ചറുമായി നേരിട്ട് കപ്ൾ ചെയ്തിട്ടില്ല, കോൾ ചെയ്യുന്നവർ ഐഡിൾ സമയത്ത് `into_parts` / `from_parts` വഴി അടിത്തട്ടിലെ `TcpStream`-ഉം `TlsState`-ഉം തിരികെ എടുത്ത് `hio_tcp::idle::IdleTcpSet`-ന് ഏൽപ്പിക്കാം.
- ALPN നെഗോഷിയേഷൻ: `alpn_protocol` ഹാൻഡ്‌ഷേക്കിൽ തിരഞ്ഞെടുത്ത ആപ്ലിക്കേഷൻ പ്രോട്ടോക്കോൾ തിരികെ നൽകുന്നു; 16 ബൈറ്റ് കോംപാക്റ്റ് സ്റ്റോറേജിൽ സാധാരണ പ്രോട്ടോക്കോളുകളും 14 ബൈറ്റിൽ കവിയാത്ത കസ്റ്റം പ്രോട്ടോക്കോളുകളും ഇൻലൈനായി സൂക്ഷിക്കുന്നു, അതിലേറെ ദൈർഘ്യമുള്ള പ്രോട്ടോക്കോളുകൾ സ്വയം സ്ട്രിംപ് ബോക്സ് സ്റ്റോറേജിലേക്ക് മാറുന്നു, കേർണൽ അൺലോഡിംഗിന് ശേഷവും `TlsStream`, `TlsSplit`, `TlsState` എന്നിവ പൂർണ്ണമായി നിലനിൽക്കും.
- തെറ്റുകളുടെ യഥാർത്ഥത: `TlsError::Io` നേരിട്ട് `hio_trait::IoError` വഹിക്കുന്നു; അടിത്തട്ടിലെ തെറ്റുകളുടെ തരവും ഒറിജിനൽ കോഡും `io::Error`-ലേക്ക് മാപ്പ് ചെയ്യുമ്പോൾ നഷ്ടപ്പെടുന്നില്ല, പരിവർത്തനത്തിന് അലോക്കേഷനും വേണ്ടതില്ല.
- ഫുൾ-ഡ്യൂപ്ലെക്സ് വിഭജനം: `into_split_with` കോൾ ചെയ്യുന്നവർ നൽകുന്ന ക്ലോസർ ഉപയോഗിച്ച് കണക്ഷനെ `TlsReadHalf`, `TlsWriteHalf` എന്നിവയായി വിഭജിക്കുന്നു; രണ്ടും `TlsSplit<R, W>`-ലേക്ക് ഡീറഫറൻസ് ചെയ്യപ്പെടുകയും ഒരേ TLS സ്റ്റേറ്റ് പങ്കിടുകയും ചെയ്യുന്നു; ഓരോ ദിശയ്ക്കും ഒരൊറ്റ സിംഗിൾ-കോർ ഗേറ്റ് ഉള്ളതിനാൽ റീഡും റൈറ്റും ഒരേസമയം മുന്നോട്ട് പോകാം. `TlsSplit` `is_ktls_offloaded`, `user_tls_size`, `alpn_protocol` എന്നിവ നൽകുന്നു.

## കേണൽ ഓഫ്ലോഡ് ശേഷത്തെ അർത്ഥം

റെക്കോർഡ് പ്രൊട്ടക്ഷൻ കേണലിന് കൈമാർന്ന ശേഷം, യൂസർ-മോഡ് ഏതെങ്കിലും TLS റെക്കോർഡും പാഴ്സുചെയ്യുന്നില്ല; ഇതിൽ നിന്ന് മൂന്ന് വ്യത്യാസങ്ങൾ ഉണ്ടാകുന്നു:

- Linux kTLS പാത തിരിച്ചറിഞ്ഞ് 2 ബൈറ്റ് TLS `close_notify` അലാർം പ്രോസസ്സ് ചെയ്യുന്നു. എതിർവശത്തെ സാധാരണ ക്ലോസിൽ ഉണ്ടാകുന്ന `EIO` ശുചിത്തോടെ EOF ആയ `Ok(0)`-ലേക്ക് പരിവർത്തനം ചെയ്യുകയും മറ്റ് യഥാർത്ഥ `EIO`-കൾ നിലനിർത്തുകയും ചെയ്യുന്നു. TLS 1.3-ലെ `NewSessionTicket` പോലുള്ള മറ്റ് കൈകാര്യം ചെയ്യാത്ത കൺട്രോൾ റെക്കോർഡുകൾ ഇപ്പോഴും `EIO` വഴി വെളിപ്പെടുത്തപ്പെടുന്നു; അൺലോഡ് ചെയ്ത സെർവറിന് എതിർവശം സാധാരണ `recv`/`read` ഉപയോഗിച്ച് വായിക്കുന്നുവെങ്കിൽ `send_tls13_tickets = 0` ആയി സജ്ജീകരിക്കണം.
- കേണൽ സ്വയം `close_notify` പുറപ്പെടുവിക്കുന്നില്ല; ഓഫ്ലോഡ് ശേഷം `shutdown` TCP പാർഷ്യൽ ഷട്ട്ഡൗൺ മാത്രം ചെയ്യുന്നു.
- KeyUpdate-ഉം സെഷൻ ടിക്കറ്റ് കാഷും യൂസർ-സ്പേസ് സ്റ്റേറ്റ് മെഷീനൊപ്പം വിട്ടുകളയപ്പെടുന്നു. കേർണൽ റെക്കോർഡുകൾ ഡീക്രിപ്റ്റ് ചെയ്യുന്നതിനാൽ `KeyUpdate`, `NewSessionTicket` എന്നിവ യൂസർ-സ്പേസിലേക്ക് തിരികെ വരുന്നില്ല; kTLS-ന് പുതിയ കീകൾ ഇൻസ്റ്റാൾ ചെയ്യാനുള്ള ഇന്റർഫേസുമില്ല. അതിനാൽ അൺലോഡ് ചെയ്ത കണക്ഷൻ `KeyUpdate`-കളെ പിന്തുടരുകയോ ക്രിപ്റ്റോഗ്രാഫിക് സ്യൂട്ടുകളുടെ രഹസ്യതാ പരിധി ട്രാക്ക് ചെയ്യുകയോ ചെയ്യുന്നില്ല. ദീർഘകാല കണക്ഷനുകൾ ഈ പരിധിയിലെത്തുന്നതിന് മുമ്പ് സ്വയം പുനർനിർമ്മിക്കുകയോ യൂസർ-സ്പേസ് TLS-ൽ തുടരുകയോ വേണം.

## ഫയൽ ഘടന

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract`, `KtlsState` എന്നിവ. ചുമതലകൾക്കനുസരിച്ച് `connector.rs` (ക്ലയന്റും സെർവറും എൻട്രി പോയിന്റുകൾ), `state.rs` (സ്റ്റേറ്റ് മെഷീനും റെക്കോർഡ് വിൻഡോവും), `record/` (റെക്കോർഡ് എൻക്രിപ്ഷൻ-ഡീക്രിപ്ഷൻ: `mod.rs` ഡിസ്പാച്ച്, `decrypt.rs` ഡീക്രിപ്ഷൻ, `encrypt.rs` എൻക്രിപ്ഷൻ), `drive.rs` (ട്രാൻസ്മിറ്റ് ഡ്രൈവർ), `rw.rs` (റീഡ്-റൈറ്റ് ട്രാൻസ്മിറ്റ്), `handshake.rs` (ഹാൻഡ്‌ഷേക്ക്, റിഫ്രഷ്, ക്ലോസ്), `split.rs` (`TlsSplit`-ഉം റീഡ്-റൈറ്റ് ഹാഫുകളും), `sni.rs` (ഇൻക്രിമെന്റൽ ClientHello SNI സ്നിഫിംഗും സ്ലൈസ് പാർസറും), `ktls.rs` (കേർണൽ അൺലോഡിംഗ്), `idle.rs` (`TlsState`-ഉം ഡീകംപോസിഷൻ-കംപോസിഷൻ എൻട്രി പോയിന്റുകളും) എന്നിങ്ങനെ വിഭജിച്ചിരിക്കുന്നു.
- `src/ktls.rs`: ട്രാഫിക് കീകളെ `KtlsKey`-ലേക്ക് പരിവർത്തനം ചെയ്യുന്ന പ്യൂർ Rust കോഡ്. അൺലോഡിംഗ് പരിശോധനയും സോക്കറ്റ് ഇൻസ്റ്റലേഷനും `AsKtlsFd` ട്രാൻസ്മിറ്റ് കോൺട്രാക്റ്റിന്റെ ഭാഗമാണ്; ഈ ക്രേറ്റ് പ്ലാറ്റ്ഫോം പാക്കേജുകൾക്ക് പേരുകൾ നൽകുന്നില്ല.
- `src/error.rs`: `TlsError`-ഉം `io::Error`-ലേക്കുള്ള മാപ്പും. `Io` വേരിയന്റ് `hio_trait::IoError` യഥാതഥമായി സൂക്ഷിക്കുന്നു.
- `examples/tls_echo.rs`: ഹാൻഡ്‌ഷേക്ക്, എക്കോ, ക്ലോസ് എന്നിവയുടെ സമ്പൂർണ ഡെമോ; `examples/sni_resolver.rs`: SNI പാർസിംഗ് കാൾബാക്ക് വഴി കോൺഫിഗ്‌റേഷൻ നൽകുന്ന ഹാൻഡ്‌ഷേക്കിന്റെ ഡെമോ.

## ഉപയോഗവും ഇന്റർഫേസുകളും

ക്ലയന്റുകൾ `TlsConnector::connect` ഉപയോഗിക്കുകയും സെർവറുകൾ `TlsAcceptor::accept` ഉപയോഗിക്കുകയും ചെയ്യുന്നു. രണ്ടും `TlsIo` നടപ്പിലാക്കുന്ന ഏതൊരു സ്ട്രീമും സ്വീകരിക്കുന്നു; രണ്ടും ക്ലോൺ ചെയ്യാനാകും. നിർമ്മാണ സമയത്ത് നൽകുന്ന `Rc<BufPool>` ഓരോ സ്ട്രീമിനും വിൻഡോ നൽകുകയും കോർ ബഫറുകളുമായി ഒരേ 1 Hz റീസൈക്കിംഗ് സംവിധാനം പങ്കിടുകയും ചെയ്യുന്നു.

സാധാരണ ബിൽഡിൽ `TlsIo` എന്നത് `AsyncReadRentVec + AsyncWriteRentVec`-ന് തുല്യമാണ്. Linux-ൽ `ktls` സജീവമാണെങ്കിൽ `AsKtlsFd` കൂടി ആവശ്യമാണ്. `TlsStream::get_ref` അടിത്തട്ടിലെ ട്രാൻസ്മിറ്റിനെ ബോറോ ചെയ്യുന്നു.

SNI അനുസരിച്ച് സർട്ടിഫിക്കറ്റ് മാറുമ്പോൾ `TlsAcceptor::accept_with_resolver` ഉപയോഗിക്കുക. ഇത് ആദ്യത്തെ ClientHello ഒരു പൂൾ ചെയ്ത ബ്ലോക്കിലേക്ക് വായിക്കുകയും, ക്ലയന്റ് നൽകുന്ന ഹോസ്റ്റ്നാമിനെ അടിസ്ഥാനമാക്കി റെസല്യൂഷൻ കാൾബാക്കിനായി കാത്തിരിക്കുകയും, തുടർന്ന് അതേ ബ്ലോക്ക് ഹാൻഡ്‌ഷേക്കിന് കൈമാറുകയും ചെയ്യുന്നതിനാൽ എൻക്രിപ്റ്റ് ചെയ്ത ഡാറ്റ വീണ്ടും വായിക്കേണ്ടതില്ല. കാൾബാക്ക് `None` തിരികെ നൽകിയാൽ `TlsError::NoCertificate` ഉപയോഗിച്ച് കണക്ഷൻ അവസാനിപ്പിക്കും.

താഴെക്കൊടുത്തിരിക്കുന്ന ഉദാഹരണം `examples/sni_resolver.rs`-നോട് അനുരൂപമാണ്:

```rust
//! ഒരു സിമുലേറ്റ് ചെയ്ത TLS കണക്ഷനിൽനിന്ന് SNI ഉപയോഗിച്ച് സർവർ കോൺഫിഗറേഷൻ പാർസ് ചെയ്യുന്നു.
//!
//! സർട്ടിഫിക്കറ്റ് പ്രോസസ്സിനുള്ളിൽ തന്നെ സൃഷ്ടിക്കുന്നു; റെസല്യൂഷൻ കാൾബാക്കിന് ക്ലയന്റ് നൽകുന്ന ഹോസ്റ്റ്നാമം കാണാനാകും. സർവർ ഒരു പേലോഡ് വായിച്ചശേഷം
//! കണക്ഷൻ അടയ്ക്കും. മുഴുവൻ പ്രക്രിയയും നിർണായക മെമ്മറി ബാക്കൻഡിൽ നടക്കുന്നതാണ്.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its result to stdout"
)]
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{net::Ipv4Addr, rc::Rc};

use hio_buf::{ReadRentExt, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpSock};
use hio_tls::{TlsAcceptor, TlsConnector};
use hio_trait::{AsyncWriteRent, Domain, DriverCfg, IoError, SockCfg};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};
use rustls_graviola_quic::default_provider;

/// സെൽഫ്-സൈൻ ചെയ്ത സർട്ടിഫിക്കറ്റിൽ ഉൾപ്പെടുന്ന സർവർ പേര്.
const SERVER_NAME: &str = "tenant.example.com";

/// ക്ലയന്റ് അയയ്ക്കുന്ന ബൈറ്റുകൾ.
const PAYLOAD: &[u8] = b"ping";

/// ഒരേ സെൽഫ്-സൈൻ ചെയ്ത സർട്ടിഫിക്കറ്റ് ഉപയോഗിക്കുന്ന ക്ലയന്റ്-സർവർ കോൺഫിഗറേഷനുകൾ നിർമിക്കുന്നു.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let cert_der = CertificateDer::from(hio_fixture::LOCALHOST_CERT_DER);
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(hio_fixture::KEY_DER));
  let mut root_store = RootCertStore::empty();
  root_store.add(cert_der.clone()).expect("trust anchor");
  let client = ClientConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_root_certificates(root_store)
    .with_no_client_auth();
  let server = ServerConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

fn main() -> Result<(), IoError> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (client_cfg, server_cfg) = pair_cfg();
  let pool = core.shared_pool();
  let client_pool = Rc::clone(&pool);
  let listener = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let addr = listener.local_addr()?;

  exec.block_on(async move {
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = TlsAcceptor::accept_with_resolver(&pool, stream, async |sni| {
        assert_eq!(sni, Some(SERVER_NAME), "the client presented a host name");
        Some(server_cfg.clone())
      })
      .await?;
      let (res, _payload) = tls.read_exact(vec![0u8; PAYLOAD.len()]).await;
      res?;
      println!("resolved {SERVER_NAME} from SNI");
      tls.shutdown().await?;
      listener.close().await?;
      Ok::<_, IoError>(())
    });

    let stream = TcpSock::with_opt(core, Domain::V4, SockCfg::new().with_nodelay(true))
      .connect(addr)
      .await?;
    let mut tls = TlsConnector::new(client_cfg, client_pool)
      .connect(SERVER_NAME, stream)
      .await?;
    let (res, _sent) = tls.write_all(PAYLOAD.to_vec()).await;
    res?;
    tls.shutdown().await?;
    server.await??;
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

`parse_client_hello_sni` QUIC-ന്റെ `CRYPTO` സ്ട്രീമുകൾ പുനഃഉപയോഗിക്കുന്നതിനായി അതേ സ്ലൈസ് പാർസർ വെളിപ്പെടുത്തുന്നു: ഒരു ബൈറ്റ് ടൈപ്പും മൂന്ന് ബൈറ്റ് നീളവും ഉൾപ്പെടാത്ത ClientHello-യുടെ ഹാൻഡ്‌ഷേക്ക് ബോഡി നൽകുമ്പോൾ, ആദ്യത്തെ DNS പേര് വായിക്കുന്നു.

കാഷിങ് തന്ത്രം കോൾ ചെയ്യുന്ന ഭാഗത്തിന്റെ ഉത്തരവാദിത്വമാണ്; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) ഈ ഹുക്കിന് മുകളിൽ സിംഗിൾ-കോർ സർട്ടിഫിക്കറ്റ് കാഷ് നൽകുന്നു.

കേണൽ ഓഫ്ലോഡ് സജീവമാക്കാൻ, ആദ്യം കീ എക്സ്ട്രാക്ഷൻ ഓൺ ചെയ്യുക, തുടർന്ന് ലിനക്സ് ബിൽഡിൽ `ktls` ഫീച്ചർ സജീവമാക്കുക:

```rust
use std::sync::Arc;

use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder_with_provider(Arc::new(
  rustls_graviola_quic::default_provider(),
))
.with_safe_default_protocol_versions()
.expect("safe protocol versions")
.with_root_certificates(root_store)
.with_no_client_auth();
cfg.enable_secret_extraction();
```

## കേർണൽ അൺലോഡിങ് സ്ഥിതി

`TlsStream::ktls_state()` ഈ കണക്ഷൻ ഏത് ഘട്ടത്തിലെത്തിയെന്ന് വെളിപ്പെടുത്തുന്നു; `is_ktls_offloaded()` എന്നത് `ktls_state() == KtlsState::Offloaded`-ന് തുല്യമാണ്:

- `Unsupported`: ഇപ്പോഴും യൂസർ-സ്പേസ് TLS ആണ്—ബിൽഡിൽ `ktls` ഇല്ല, ട്രാൻസ്പോർട്ടിന് നഗ്ന ഡിസ്ക്രിപ്റ്റർ ലഭിക്കുന്നില്ല, കേർണലിൽ `tls` മോഡ്യൂൾ ഇല്ല, അല്ലെങ്കിൽ യൂസർ-സ്പേസ് സ്റ്റേറ്റ് മെഷീൻ ഇനിയും ഒഴിച്ചുമാറ്റാത്ത റെക്കോർഡുകൾ കാത്തുവെച്ചിട്ടുണ്ട്;
- `CipherUnsupported`: കരാറിലെത്തിയ സൈഫർ സ്യൂട്ടിന് കേർണൽ റെക്കോർഡ് ഫോർമാറ്റ് ഇല്ല; കേർണലിന് മറ്റ് സ്യൂട്ടുകൾ അൺലോഡ് ചെയ്യാൻ കഴിഞ്ഞാലും ഇത് യൂസർ-സ്പേസിൽ തന്നെ തുടരും;
- `Offloaded`: കേർണൽ റെക്കോർഡ് പ്രൊട്ടക്ഷൻ ഏറ്റെടുത്തു, യൂസർ-സ്പേസ് സ്റ്റേറ്റ് മെഷീൻ വിട്ടുകൊടുത്തു;
- `Failed`: കീ ഹാൻഡ്‌ഓവർ യൂസർ-സ്പേസ് സ്റ്റേറ്റ് മെഷീൻ ഏറ്റെടുത്തെങ്കിലും ഇൻസ്റ്റാളേഷൻ പരാജയപ്പെട്ടു; ഇനി ഈ കണക്ഷൻ `ConnectionAborted` എന്ന് പിശക് നൽകും.

`hio_trait::Cap::ktls` വിവരിക്കുന്നത് "കമ്പൈൽ സമയത്തും ഡിറ്റക്ഷൻ സമയത്തും ലഭ്യമാണോ" എന്നതാണ്; `KtlsState` വിവരിക്കുന്നത് "ഈ സ്ട്രീം യഥാർഥത്തിൽ ഏത് ഘട്ടത്തിലെത്തി" എന്നതാണ്. ഇവ രണ്ടും കലർത്തരുത്. `USER_TLS_SIZE` ഒരു യൂസർ-സ്പേസ് കണക്ഷൻ സ്റ്റേറ്റ് മെഷീനിന്റെ പരമാവധി ബൈറ്റ് പരിധിയാണ്; `user_tls_size` ഈ സ്ട്രീം നിലവിൽ ഉപയോഗിക്കുന്നത് തിരികെ നൽകും, അൺലോഡ് ചെയ്തശേഷം അത് 0 ആയിരിക്കും.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret`, `ktls_key_of_raw` എന്നിവ rustls പതിപ്പ്, സൈഫർ സ്യൂട്ട്, ട്രാഫിക് കീ എന്നിവയെ kTLS പ്രതിനിധാനത്തിലേക്കുള്ള പരിവർത്തനങ്ങളായി വെളിപ്പെടുത്തുന്നു; കൺസ്ട്രക്ഷൻ ഡ്രൈവർ സൈഡിലെ ഇൻസ്റ്റാളേഷൻ പാരാമീറ്ററുകൾ നിർമിക്കുമ്പോൾ മാത്രമാണ് ഇവ ഉപയോഗിക്കുന്നത്.

rustls കോൺഫിഗറേഷനിൽ `alpn_protocols` സെറ്റ് ചെയ്ത ശേഷം, ഹാൻഡ്ഷേക്ക് പൂർത്തിയായ ഉടൻ തലേലൂ ഫലം ചോദിക്കാം:

```rust
let proto = tls.alpn_protocol();
```

## വായന/എഴുത്ത് വിഭജനം

ഹാൻഡ്ഷേക്ക് പൂർത്തിയായ ശേഷം `TlsStream`-നെ രണ്ട് പകര്യായി വിഭജിക്കാം, വായനയും എഴുത്തും ഓരോന്നും സ്വതന്ത്രമായി മുന്നോട്ട് പോകുക:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` ഒരു `FnOnce(S) -> (R, W)` മാത്രം സ്വീകരിക്കുന്നു, അതിനാൽ TLS പാത് ഏത് സ്പെസിഫിക് സോക്കറ്റ് ടൈപ്പിനും ആശ്രയിക്കുന്നില്ല; ഏത് ട്രാൻസ്മിഷൻ വിഭജിക്കാൻ കഴിയുന്ന ക്ലോസ്വറും ഉപയോഗിക്കാം.

രണ്ട് പകർക്കും TLS അവസ്ഥയും രണ്ട് ദിശകളിലുമുള്ള സിംഗിൾ-കോർ ലോക്കുകളും പങ്കിടുന്നു: ക്രിപ്ടോടെക്സ്റ്റ് വായന വായന ലോക്ക് മാത്രം ഉപയോഗിക്കുന്നു, റെക്കോർഡ് സെൻഡ് എഴുത്ത് ലോക്ക് മാത്രം ഉപയോഗിക്കുന്നു, ഒരു വശം നെറ്റ്‌വർക്ക് കാത്തിരിക്കുമ്പോൾ മറുവശം ഇംഗ് സെൻഡ് ചെയ്യാം. ഓരോ പകരത്തിലും `is_ktls_offloaded`, `user_tls_size`, `alpn_protocol` ലഭ്യമാണ്. വിഭജന ശേഷമുള്ള ALPN ഒരു ബൈറ്റ് കാഷിൽ നിന്ന് ഉത്തരം നൽകുന്നു; `h2`, `http/1.1`-ന് പുറമെയുള്ള പ്രോട്ടോക്കോളുകൾ വിഭജനത്തിന് മുൻപ് മാത്രം `TlsStream` റിപ്പോർട്ട് ചെയ്യുന്നു.

താഴെ പൂർണ്ണമായ റൺ ചെയ്യാവുന്ന ഉദാഹരണം `examples/tls_echo.rs`-ന് മറുപടിയായി:

```rust
//! TLS ലിസണറും TLS ക്ലയന്റും ഉപയോഗിച്ച് ഒരു പേലോഡ് എക്കോ ചെയ്യുന്നു.
//!
//! പ്രോഗ്രാം നിർണായക മെമ്മറി ബാക്കൻഡിൽ പ്രവർത്തിക്കുന്നു: സർട്ടിഫിക്കറ്റ് പ്രോസസ്സിനുള്ളിൽ തന്നെ സൃഷ്ടിക്കുന്നു; ഇരുവശത്തെയും ഹാൻഡ്‌ഷേക്കുകളും സിംഗിൾ-കോർ എക്സിക്യൂട്ടർ
//! പോളിങ് ചെയ്ത് മുന്നോട്ടുകൊണ്ടുപോകുന്നതിനാൽ, എല്ലാ പ്ലാറ്റ്‌ഫോമുകളിലും പ്രിന്റ് ചെയ്യുന്ന പേലോഡ് നീളം ഒരുപോലെയായിരിക്കും.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its result to stdout"
)]
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{net::Ipv4Addr, rc::Rc};

use hio_buf::{ReadRentExt, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpSock};
use hio_tls::{TlsAcceptor, TlsConnector};
use hio_trait::{AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, IoError, SockCfg};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};
use rustls_graviola_quic::default_provider;

/// സെൽഫ്-സൈൻ ചെയ്ത സർട്ടിഫിക്കറ്റിൽ ഉൾപ്പെടുന്ന സർവർ പേര്.
const SERVER_NAME: &str = "localhost";

/// ക്ലയന്റ് അയയ്ക്കുകയും തിരികെ ലഭിക്കാൻ പ്രതീക്ഷിക്കുകയും ചെയ്യുന്ന ബൈറ്റുകളുടെ എണ്ണം.
const PAYLOAD_LEN: usize = 64 * 1024;

/// ഒരേ സെൽഫ്-സൈൻ ചെയ്ത സർട്ടിഫിക്കറ്റ് ഉപയോഗിക്കുന്ന ക്ലയന്റ്-സർവർ കോൺഫിഗറേഷനുകൾ നിർമിക്കുന്നു.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let cert_der = CertificateDer::from(hio_fixture::LOCALHOST_CERT_DER);
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(hio_fixture::KEY_DER));
  let mut root_store = RootCertStore::empty();
  root_store.add(cert_der.clone()).expect("trust anchor");
  let client = ClientConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_root_certificates(root_store)
    .with_no_client_auth();
  let server = ServerConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

fn main() -> Result<(), IoError> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (client_cfg, server_cfg) = pair_cfg();
  let pool = core.shared_pool();
  let connector = TlsConnector::new(client_cfg, Rc::clone(&pool));
  let acceptor = TlsAcceptor::new(server_cfg, pool);
  let listener = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let addr = listener.local_addr()?;

  exec.block_on(async move {
    // സർവർ ഒരു കണക്ഷൻ സ്വീകരിച്ച് ഒരു പേലോഡ് വായിച്ച് അതേപടി തിരികെ അയയ്ക്കുന്നു.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // ക്ലയന്റ് ആദ്യം അടയ്ക്കുന്നു; അതിനുമുമ്പ് എക്കോ ചെയ്ത ഡാറ്റ ഇപ്പോഴും വായിക്കാനാകും.
      let (res, _end) = tls.read(vec![0u8; 1]).await;
      res?;
      tls.shutdown().await?;
      listener.close().await?;
      Ok::<_, IoError>(PAYLOAD_LEN)
    });

    let bound = TcpSock::with_opt(core, Domain::V4, SockCfg::new().with_nodelay(true));
    let stream = bound.connect(addr).await?;
    let mut tls = connector.connect(SERVER_NAME, stream).await?;
    let (res, _sent) = tls.write_all(vec![b'e'; PAYLOAD_LEN]).await;
    res?;
    let (res, echo) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
    res?;
    assert!(
      echo.iter().all(|&byte| byte == b'e'),
      "the echo changed the payload"
    );
    assert!(!tls.is_ktls_offloaded(), "the mock has no kernel offload");
    println!("echoed {} bytes", echo.len());

    // ക്ലയന്റിന്റെ ക്ലോസ് നോട്ടീസ് സർവറിന്റെ വായന അവസാനിപ്പിക്കുന്നു; ട്രാൻസ്പോർട്ട് ക്ലോസ് ചെയ്യുന്നതിനുമുമ്പ് സർവർ
    // സ്വന്തം ക്ലോസ് നോട്ടീസ് അയയ്ക്കുന്നു.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## പ്രകടന മൂല്യനിർണയ വിശദാംശങ്ങൾ

${ ./bench/detail.md }
