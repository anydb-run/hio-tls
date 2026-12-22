# hio_tls

hio ର TLS ସ୍ତର। ଏହା ସିଧାସଳଖ [rustls](https://docs.rs/rustls) ର ବଫର୍-ହୀନ ଷ୍ଟେଟ୍‌ମେସିନ୍‌କୁ ଚାଳନା କରେ, ଯେକୌଣସି `AsyncReadRentVec + AsyncWriteRentVec` ଧାରା ଉପରେ ଚାଲେ, ଏବଂ ପ୍ରତ୍ୟେକ ସଂଯୋଗ ପାଇଁ ଆଉ 16 KB ଇନ୍‌ପୁଟ୍/ଆଉଟ୍‌ପୁଟ୍ ବଫର୍ ସ୍ଥାୟୀ ଭାବେ ରଖାଯାଏ ନାହିଁ।

ସାଇଫରଟେକ୍ସ୍ଟକୁ ବଫର ପୁଲର ଗୋଟିଏ ବ୍ଲକରେ ପଢ଼ିବା ପରେ ଏହାକୁ ସେହି ସ୍ଥାନରେ rustlsକୁ ପ୍ରକ୍ରିୟାକରଣ ପାଇଁ ଦିଆଯାଏ; ଡିକ୍ରିପ୍ଟ ହୋଇଥିବା ପ୍ଲେନ୍‌ଟେକ୍ସ୍ଟ ସିଧାସଳଖ କଲରର ବଫରରେ ଲେଖାଯାଏ। ବ୍ଲକ ସମ୍ପୂର୍ଣ୍ଣ ବ୍ୟବହୃତ ହେଲାମାତ୍ରେ ତାହାକୁ ତୁରନ୍ତ ପୁଲକୁ ଫେରାଇ ଦିଆଯାଏ। ନିଷ୍କ୍ରିୟ କିପ୍-ଆଲାଇଭ୍ ସଂଯୋଗଗୁଡ଼ିକ କୌଣସି ବଫର ବ୍ଲକ ଅଧିକାରରେ ରଖନ୍ତି ନାହିଁ ଏବଂ ୟୁଜର୍‌ସ୍ପେସ୍ ଷ୍ଟେଟ୍ ମେସିନ ପ୍ରାୟ 1.2 KB ଅଟେ।

ଡିଫଲ୍ଟରେ ଏହି ଫିଚର ସକ୍ରିୟ ନୁହେଁ। Linux ଉପରେ `ktls` ସକ୍ରିୟ କଲେ, ହ୍ୟାଣ୍ଡଶେକ୍ ସମ୍ପୂର୍ଣ୍ଣ ହେବା ମାତ୍ରେ ଇନ୍‌ପୁଟ୍/ଆଉଟ୍‌ପୁଟ୍ କୀଗୁଡ଼ିକ କର୍ଣ୍ଣେଲ୍‌କୁ ହସ୍ତାନ୍ତର ହୁଏ: ରେକର୍ଡ ସୁରକ୍ଷା ସକେଟ୍‌କୁ ସ୍ଥାନାନ୍ତରିତ ହୁଏ, ୟୁଜର୍-ସ୍ପେସ୍ TLS ମେମୋରି 0 କୁ ହ୍ରାସ ପାଏ, `send_file` ଭଳି ଜିରୋ-କପି ସେଣ୍ଡରଗୁଡ଼ିକ ସିଧାସଳଖ ଏନ୍‌କ୍ରିପ୍ଟେଡ୍ ସଂଯୋଗ ଉପରେ ପ୍ରଭାବ ପକାଇପାରେ। `ktls_compiled()` କମ୍ପାଇଲ୍-ଟାଇମ୍‌ରେ ବର୍ତ୍ତମାନର ବିଲ୍ଡରେ ଏହି ସାମର୍ଥ୍ୟ ଅଛି କି ନାହିଁ ରିପୋର୍ଟ କରେ, କର୍ଣ୍ଣେଲ୍ ପ୍ରୋବ୍ କରେ ନାହିଁ।

## ପର୍ଫରମାନ୍ସ ମୂଲ୍ୟାଙ୍କନ

${ ./bench.md }

## ମୁଖ୍ୟ ବିଶେଷତା

- ବଫର୍‌ବିହୀନ ଷ୍ଟେଟ୍ ମେସିନ: ସଂଯୋଗ କେବଳ rustls ର ଅବସ୍ଥା ଓ କି ଟେବୁଲ୍ ରଖେ, ଆକାର ବଢ଼ାଇହେବ ରେକର୍ଡ ଡବଲ୍ ବଫରିଂ ରହେ ନାହିଁ।
- ନିଷ୍କ୍ରିୟ ଅବସ୍ଥାରେ ଶୂନ ବ୍ୟବହାର: ସାଇଫରଟେକ୍ସ୍ଟ ୱିଣ୍ଡୋ (`rx_buf`) ଓ ଅସ୍ଥାୟୀ ପ୍ଲେନ୍‌ଟେକ୍ସ୍ଟ (`PlainBuf`) ଦୁଇଟି ସ୍ୱତନ୍ତ୍ର ବ୍ଲକ, ଯାହାକୁ ଆବଶ୍ୟକତା ଅନୁସାରେ ଆବଣ୍ଟନ କରାଯାଏ; ପ୍ରତ୍ୟେକ ଖାଲି ହୋଇଗଲେ କିମ୍ବା ନିଷ୍କ୍ରିୟ ଥିଲେ ତୁରନ୍ତ `BufPool`କୁ ଫେରିଯାଏ, `live_block_cnt` 0 କୁ ଫେରିଆସେ; ସାଇଫରଟେକ୍ସ୍ଟ ୱିଣ୍ଡୋ 4 KB ରୁ ଆରମ୍ଭ ହୋଇ ଆବଶ୍ୟକତା ଅନୁସାରେ ବଢ଼େ।
- ରେକର୍ଡ-ସ୍ତରୀୟ ଷ୍ଟ୍ରିମ୍ ଇନ୍-ଆଉଟ୍ ପଢ଼ାଲେଖା: ପ୍ରତ୍ୟେକ ପଢ଼ାରେ ଗୋଟିଏ ରେକର୍ଡକୁ ପ୍ରକ୍ରିୟା କରାଯାଏ; ବଡ଼ ବଫର୍‌ରେ ଲେଖା ସ୍ୱୟଂଚାଳିତ ଭାବେ ଅନେକ ରେକର୍ଡରେ ବିଭକ୍ତ ହୋଇ ଏକକ କଲ୍‌ରେ ସର୍ବାଧିକ 64 KB ପର୍ଯ୍ୟନ୍ତ ବ୍ୟାଚ୍‌ରେ ପଠାଯାଏ। ବ୍ୟାଚ୍‌କୃପ୍ତ ସିଫର୍‌ଟେକ୍ସ୍ଟକୁ ଗୋଟିଏ ପୁଲ୍ ବ୍ଲକ୍ ଭାବେ ଏକକ `write_all` ମାଧ୍ୟମରେ ଲେଖାଯାଏ, ଯେତେବେଳେ ଛୋଟ ବଫର୍‌ରେ ବାକି ରହିଥିବା ପ୍ଲେନ୍‌ଟେକ୍ସ୍ଟ ପରବର୍ତ୍ତୀ ପଢ଼ା ପର୍ଯ୍ୟନ୍ତ ସଂରକ୍ଷିତ ରହେ; ସଂରକ୍ଷଣ ଝରିକା ମଧ୍ୟ ପୂର୍ଣ୍ଣ ହେଲେ, rustls ଭିତରେ ଡିକ୍ରିପ୍ଟ ହୋଇଥିବା ରେକର୍ଡଗୁଡ଼ିକୁ ମଧ୍ୟ ପରବର୍ତ୍ତୀ ପଢ଼ା ପର୍ଯ୍ୟନ୍ତ ରଖାଯାଏ, ସେଗୁଡ଼ିକ ପରିବହନ ପାଇଁ ଅପେକ୍ଷା କରିବେ ନାହିଁ।
- ସୁନିୟନ୍ତ୍ରିତ ଅର୍ଧ-ବନ୍ଦ: ୟୁଜର୍‌ସ୍ପେସ୍ ପଥରେ `shutdown` ପ୍ରଥମେ `close_notify` ପଠାଏ ଏବଂ ତା'ପରେ ଅନ୍ତର୍ନିହିତ ଲେଖନ ଦିଗକୁ ବନ୍ଦ କରେ; ବିପରୀତ ପ୍ରାନ୍ତ ବନ୍ଦ କଲା ପରେ ପଠନ 0 ଫେରାଏ, ତଥ୍ୟ ଛିଣ୍ଡିଯାଇଥିଲେ `UnexpectedEof` ତ୍ରୁଟି ଦିଏ।
- କର୍ଣ୍ଣେଲ୍ ଅନଲୋଡ୍: `ktls` ଫିଚର ଅଧୀନରେ ପରିବହନର `AsKtlsFd` `ktls_supported()` ଏବଂ ନେଗ୍ ବ୍ଡେସ୍କ୍ରିପ୍ଟର୍ ରିପୋର୍ଟ କରେ; ହ୍ୟାଣ୍ଡଶେକ୍ ସମ୍ପୂର୍ଣ୍ଣ ଏବଂ ଅବଶିଷ୍ଟ ଡାଟା ନାହିଁ ବେଳେ କୀଗୁଡ଼ିକ ଡ୍ରାଇଭରର `install_ktls` କୁ ହସ୍ତାନ୍ତର କରାଯାଏ, ଡ୍ରାଇଭର kTLS ସ୍ଥାପନ କରେ। ପରିବହନ କିମ୍ବା କର୍ଣ୍ଣେଲ୍ ସମର୍ଥନ ନକଲେ ସ୍ୱଚ୍ଛଳ ଭାବେ ୟୁଜର୍-ସ୍ପେସ୍‌ରେ ରହେ। ଏହି crate `hio_linux_sys` ଉପରେ ସିଧାସଳଖ ନିର୍ଭର କରେ ନାହିଁ।
- ପାରସ୍ପରିକ ପାସ୍‌ଥ୍ରୁ ଏବଂ ଶୂନ୍ୟ ଯୁଗ୍ମନ: `TlsStream` `AsDriverSock` କୁ ଫରୱାର୍ଡ କରେ, `hio_fs::send_file` ସିଧାସଳଖ TLS ଧାରା ଉପରେ ଲେଖିପାରେ; ଏହି crate ଇଡଲ୍ ବ୍ୟାଚ୍ ଲିସେନିଂ ଫିଚର ସହ ସିଧାସଳଖ ଯୁଗ୍ମିତ ନୁହେଁ, କଲର୍ ଇଡଲ୍ ସମୟରେ `into_parts` / `from_parts` ମାଧ୍ୟମରେ ଅଧୋଲେଖା `TcpStream` ଏବଂ `TlsState` ପୁନଃଲଭ୍ୟ କରି `hio_tcp::idle::IdleTcpSet` କୁ ପରିଚାଳନା ପାଇଁ ଦେଇପାରେ।
- ALPN ନିଷ୍କରିତ: `alpn_protocol` ହ୍ୟାଣ୍ଡଶେକ୍‌ରେ ଚୟିତ ଆପ୍ଲିକେସନ୍ ପ୍ରୋଟୋକଲ୍ ଫେରାଏ; 16-ବାଇଟ୍ ଘନୀଭୂତ ସଂରକ୍ଷଣରେ ସାଧାରଣ ଏବଂ 14 ବାଇଟ୍ ପର୍ଯ୍ୟନ୍ତ କଷ୍ଟମ୍ ପ୍ରୋଟୋକଲ୍ ଇନଲାଇନ୍ ଭାବେ ରଖାଯାଏ, ଅତ୍ୟଧିକ ଦୀର୍ଘ ପ୍ରୋଟୋକଲ୍ ସ୍ୱୟଂଚାଳିତ ଭାବେ ସ୍ଲିମ୍-ବକ୍ସ ସଂରକ୍ଷଣକୁ ଫେରିଯାଏ, `TlsStream`, `TlsSplit` ଏବଂ `TlsState` କର୍ଣ୍ଣେଲ୍ ଅନଲୋଡ୍ ପରେ ମଧ୍ୟ ସମ୍ପୂର୍ଣ୍ଣ ଭାବେ ସଂରକ୍ଷିତ ରହେ।
- ତ୍ରୁଟି-ନିର୍ଭୁତତା: `TlsError::Io` ସିଧାସଳଖ `hio_trait::IoError` ବହନ କରେ; ଅଧୋଲେଖା ତ୍ରୁଟି ପ୍ରକାର ଏବଂ ମୂଳ କୋଡ୍ `io::Error` କୁ ମ୍ୟାପ୍ କରିବା ସମୟରେ ହଜିଯାଏ ନାହିଁ, ରୂପାନ୍ତରଣରେ କୌଣସି ଆଲୋକେସନ୍ ହୁଏ ନାହିଁ।
- ପୂର୍ଣ୍ଣ-ଡୁପ୍ଲେକ୍ସ ବିଭାଜନ: `into_split_with` କଲର୍‌ଙ୍କ ଦ୍ୱାରା ପ୍ରଦତ୍ତ କ୍ଲୋଜର୍ ଅନୁସାରେ ସଂଯୋଗକୁ `TlsReadHalf` ଏବଂ `TlsWriteHalf` ରେ ବିଭକ୍ତ କରେ; ଉଭୟ `TlsSplit<R, W>` କୁ ଡିରେଫରେନ୍ସ କରେ, ସମାନ TLS ଷ୍ଟେଟ୍‌କୁ ସେୟାର୍ କରେ, ପ୍ରତ୍ୟେକ ଦିଗ ପାଇଁ ଗୋଟିଏ ସିଙ୍ଗଲ୍-କୋର୍ ଗେଟ୍, ପଠନ ଓ ଲେଖନ ଏକାସାଙ୍ଗେ ଆଗକୁ ବଢ଼ିପାରେ। `TlsSplit` `is_ktls_offloaded`, `user_tls_size` ଏବଂ `alpn_protocol` ପ୍ରଦାନ କରେ।

## କର୍ଣ୍ଣେଲ ଅଫଲୋଡ ପରର ଆଚରଣ

ରେକର୍ଡ ସୁରକ୍ଷା କର୍ଣ୍ଣେଲକୁ ହସ୍ତାନ୍ତର ହେବା ପରେ, ୟୁଜର୍‌ସ୍ପେସ ଆଉ କୌଣସି TLS ରେକର୍ଡ ବିଶ୍ଳେଷଣ କରେ ନାହିଁ, ଫଳରେ ତିନୋଟି ପାର୍ଥକ୍ୟ ସୃଷ୍ଟି ହୁଏ:

- Linux kTLS ପଥ 2-ବାଇଟ୍ TLS `close_notify` ଆଲର୍ଟକୁ ଚିହ୍ନଟ କରି ସେଥିକୁ ଗ୍ରହଣ କରେ; ପାର୍ଶ୍ୱର ସ୍ୱାଭାବିକ ବନ୍ଦରୁ ସୃଷ୍ଟ `EIO` କୁ ସୁତୁର ଭାବେ EOF `Ok(0)` ରେ ପରିଣତ କରେ ଏବଂ ଅନ୍ୟ ବାସ୍ତବ `EIO` ଗୁଡ଼ିକୁ ସଂରକ୍ଷିତ ରଖେ। ଅନ୍ୟ ଅପ୍ରକୃତ କଣ୍ଟ୍ରୋଲ୍ ରେକର୍ଡଗୁଡ଼ିକ (ଯେପରି TLS 1.3 ର `NewSessionTicket`) ଏବେ ମଧ୍ୟ `EIO` ମାଧ୍ୟମରେ ଉପଲବ୍ଧ ହୁଏ, ଅନଲୋଡ୍ ହୋଇଥିବା ସର୍ଭରରେ ପାର୍ଶ୍ୱ ସାଧାରଣ `recv`/`read` ଦ୍ୱାରା ପଢ଼ିଲେ, `send_tls13_tickets = 0` ସେଟ୍ କରିବା ଉଚିତ।
- କର୍ଣ୍ଣେଲ ସ୍ୱୟଂ `close_notify` ପଠାଇପାରେ ନାହିଁ, ଅଫଲୋଡ ପରର `shutdown` କେବଳ TCP ଅର୍ଧ-ବନ୍ଦ କରେ।
- KeyUpdate ଏବଂ ସେସନ୍ ଟିକେଟ୍ କ୍ୟାଶ୍ ୟୁଜର୍-ସ୍ପେସ୍ ଷ୍ଟେଟ୍‌ମେସିନ୍ ସହିତ ମୁକ୍ତ ହୁଏ। କର୍ଣ୍ଣେଲ୍ ରେକର୍ଡ ଡିକ୍ରିପ୍ଟ କରେ, `KeyUpdate`, `NewSessionTicket` ୟୁଜର୍-ସ୍ପେସ୍‌କୁ ଫେରିନାହିଁ, ଏବଂ kTLS ରେ ନୂଆ କୀ ସ୍ଥାପନ କରିବାର ଇଣ୍ଟରଫେସ୍ ମଧ୍ୟ ନାହିଁ, ତେଣୁ ଅନଲୋଡ୍ ହୋଇଥିବା ସଂଯୋଗ `KeyUpdate` କୁ ଅନୁସରଣ କରେ ନାହିଁ ଏବଂ କ୍ରିପ୍ଟୋ ସୁଇଟ୍‌ର ଗୋପନୀୟତା ସୀମାକୁ ଟ୍ରାକ୍ କରେ ନାହିଁ; ଦୀର୍ଘସ୍ଥାୟୀ ସଂଯୋଗଗୁଡ଼ିକୁ ସୀମା ପହଞ୍ଚିବା ପୂର୍ବରୁ ନିଜେ ପୁନର୍ଗଠନ କରିବାକୁ ହେବ, ନହେଲେ ୟୁଜର୍-ସ୍ପେସ୍ TLS ରେ ରଖିବାକୁ ହେବ।

## ଫାଇଲ୍ ବିନ୍ୟାସ

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` ଏବଂ `KtlsState`। ଦାୟିତ୍ୱ ଅନୁସାରେ `connector.rs` (କ୍ଲାଏଣ୍ଟ୍ ଓ ସର୍ଭର ପ୍ରବେଶବିନ୍ଦୁ), `state.rs` (ଷ୍ଟେଟ୍‌ମେସିନ୍ ଓ ରେକର୍ଡ ୱିଣ୍ଡୋ), `record/` (ରେକର୍ଡ ଏନ୍‌କ୍ରିପସନ୍/ଡିକ୍ରିପସନ୍: `mod.rs` ଡିସ୍ପାଚ୍, `decrypt.rs` ଡିକ୍ରିପସନ୍, `encrypt.rs` ଏନ୍‌କ୍ରିପସନ୍), `drive.rs` (ପରିବହନ ଡ୍ରାଇଭ୍), `rw.rs` (ପଠନ-ଲେଖନ ପରିବହନ), `handshake.rs` (ହ୍ୟାଣ୍ଡଶେକ୍, ରିଫ୍ରେଶ୍ ଓ ବନ୍ଦ), `split.rs` (`TlsSplit` ଏବଂ ପଠନ-ଲେଖନ ଅର୍ଦ୍ଧାଂଶ), `sni.rs` (ବୃଦ୍ଧିମୂଳକ ClientHello SNI ସ୍ନୁଫିଂ ଓ ସ୍ଲାଇସ୍ ପାର୍ସର୍), `ktls.rs` (କର୍ଣ୍ଣେଲ୍ ଅନଲୋଡ୍), `idle.rs` (`TlsState` ଓ ଡିଅଟାଚ୍‌ମେଣ୍ଟ୍ ପ୍ରବେଶବିନ୍ଦୁ) ରେ ବିଭକ୍ତ।
- `src/ktls.rs`: ଟ୍ରାଫିକ୍ କୀକୁ `KtlsKey` ରେ ରୂପାନ୍ତର କରିବାର ଶୁଦ୍ଧ Rust କୋଡ୍; ଅନଲୋଡ୍ ଡିଟେକସନ୍ ଏବଂ ସକେଟ୍ ସ୍ଥାପନ `AsKtlsFd` ପରିବହନ ଚୁକ୍ତିର ଅଂଶ, ଏହି crate କୌଣସି ପ୍ଲାଟଫର୍ମ ପ୍ୟାକେଜ୍‌କୁ ନାମ ଦିଏ ନାହିଁ।
- `src/error.rs`: `TlsError` ଏବଂ `io::Error` କୁ ମ୍ୟାପିଂ; `Io` ଭେରିଆଣ୍ଟ୍ `hio_trait::IoError` କୁ ଯଥାବସ୍ଥାରେ ସଂରକ୍ଷଣ କରେ।
- `examples/tls_echo.rs`: ହ୍ୟାଣ୍ଡଶେକ୍, ଏକୋ ଏବଂ ବନ୍ଦର ସମ୍ପୂର୍ଣ୍ଣ ପ୍ରଦର୍ଶନ; `examples/sni_resolver.rs` SNI ରିଜୋଲଭର୍ କଲ୍‌ବ୍ୟାକ୍ ଦ୍ୱାରା ପ୍ରଦାନ କରାଯାଇଥିବା କନଫିଗରେସନ୍ ସହ ହ୍ୟାଣ୍ଡଶେକ୍‌ର ପ୍ରଦର୍ଶନ।

## ବ୍ୟବହାର ଓ ଇଣ୍ଟରଫେସ୍

କ୍ଲାଏଣ୍ଟ୍ ପାଇଁ `TlsConnector::connect` ଏବଂ ସର୍ଭର ପାଇଁ `TlsAcceptor::accept` ବ୍ୟବହାର ହୁଏ। ଉଭୟ `TlsIo` ଲାଗୁ କରୁଥିବା ଯେକୌଣସି ଧାରା ଗ୍ରହଣ କରନ୍ତି, ଉଭୟ କ୍ଲୋନ୍ କରାଯାଇପାରେ; ନିର୍ମାଣ ସମୟରେ ପ୍ରଦାନ କରାଯାଇଥିବା `Rc<BufPool>` ପ୍ରତ୍ୟେକ ଧାରା ପାଇଁ ୱିଣ୍ଡୋ ଯୋଗାଏ, କୋର୍ ବଫର୍ ସହ ସମାନ 1 Hz ରିସାଇକଲିଂ ବ୍ୟବସ୍ଥାକୁ ସେୟାର୍ କରେ।

`TlsIo` ସାଧାରଣ ବିଲ୍ଡରେ `AsyncReadRentVec + AsyncWriteRentVec` ସହ ସମତୁଲ୍ୟ; Linux ରେ `ktls` ସକ୍ରିୟ ଥିଲେ `AsKtlsFd` ମଧ୍ୟ ଆବଶ୍ୟକ। `TlsStream::get_ref` ଅଧୋଲେଖା ପରିବହନକୁ ବୋରୋ କରେ।

ସର୍ଟିଫିକେଟ୍ SNI ସହିତ ବଦଳୁଥିଲେ `TlsAcceptor::accept_with_resolver` ବ୍ୟବହାର କରନ୍ତୁ। ଏହା ପ୍ରଥମ ClientHelloକୁ ପୁଲ୍ଡ ବ୍ଲକ୍‌ରେ ପଢ଼େ, କ୍ଲାଏଣ୍ଟ୍ ଦେଇଥିବା ହୋଷ୍ଟନାମ୍ ଦ୍ୱାରା ରିଜୋଲଭର୍ କଲ୍‌ବ୍ୟାକ୍‌ର ଅପେକ୍ଷା କରେ, ତା'ପରେ ସେହି ବ୍ଲକ୍‌କୁ ହ୍ୟାଣ୍ଡଶେକ୍‌କୁ ଦିଏ, ତେଣୁ ଶିଫ୍ରିଟ୍ ଡାଟାକୁ ପୁନରାବୃତ୍ତିରେ ପଢ଼ାଯାଏ ନାହିଁ। କଲ୍‌ବ୍ୟାକ୍ `None` ଫେରାଇଲେ `TlsError::NoCertificate` ଦ୍ୱାରା କନେକ୍ସନ୍ ଶେଷ ହୁଏ।

ନିମ୍ନଲିଖିତ ଉଦାହରଣଟି `examples/sni_resolver.rs` ସହିତ ମେଳ ଖାଏ:

```rust
//! ଏକ ସିମୁଲେଟେଡ୍ TLS କନେକ୍ସନ୍‌ର SNI ରୁ ସର୍ଭର୍ କନଫିଗରେସନ୍ ପାର୍ସ କରନ୍ତୁ।
//!
//! ସର୍ଟିଫିକେଟ୍ ପ୍ରୋସେସ୍ ଭିତରେ ଯାଞ୍ଚିତ ହୁଏ, ରିଜୋଲଭର୍ କଲ୍‌ବ୍ୟାକ୍ କ୍ଲାଏଣ୍ଟ୍ ଦେଇଥିବା ହୋଷ୍ଟନାମ୍ ଦେଖିପାରେ, ସର୍ଭର୍ ଏକ ପେଲୋଡ୍ ପଢ଼ିବା ପରେ
//! କନେକ୍ସନ୍ ବନ୍ଦ କରେ। ସମସ୍ତ ପ୍ରକ୍ରିୟା ଏକ ନିର୍ଦ୍ଧାରଣୀୟ ମେମୋରୀ ବ୍ୟାକ୍‌ଏଣ୍ଡ୍‌ରେ ଚାଲେ।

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

/// ସ୍ୱ-ସାଇନସ୍ ସର୍ଟିଫିକେଟ୍‌ରେ ଥିବା ସର୍ଭର୍ ନାମ।
const SERVER_NAME: &str = "tenant.example.com";

/// କ୍ଲାଏଣ୍ଟ୍ ପଠାଇଥିବା ବାଇଟ୍‌ଗୁଡ଼ିକ।
const PAYLOAD: &[u8] = b"ping";

/// ସମାନ ସ୍ୱ-ସାଇନସ୍ ସର୍ଟିଫିକେଟ୍ ପାଇଁ କ୍ଲାଏଣ୍ଟ୍ ଓ ସର୍ଭର୍ କନଫିଗରେସନ୍ ତିଆରି କରନ୍ତୁ।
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

`parse_client_hello_sni` ସମାନ ସ୍ଲାଇସ୍ ପାର୍ସର୍‌କୁ ଏକ୍ସପୋଜ୍ କରେ, ଯାହାକୁ QUIC ର `CRYPTO` ଷ୍ଟ୍ରିମ୍ ପୁନଃବ୍ୟବହାର କରିପାରେ: ClientHello ର ହ୍ୟାଣ୍ଡଶେକ୍ ବଡି (ଏକ ବାଇଟ୍ ଟାଇପ୍ ଓ ତିନି ବାଇଟ୍ ଲେଞ୍ଗ୍ଥ୍ ବାଦ୍ ଦିଅନ୍ତୁ) ପ୍ରଦାନ କଲେ, ପ୍ରଥମ DNS ନାମ ପଢ଼ାଯାଏ।

କାଶ୍ ଗଠନ କଲର୍‌ଙ୍କ ଦାୟିତ୍ୱ, [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) ଏହି ହୁକ୍ ଉପରେ ଏକକ-କୋର୍ ସର୍ଟିଫିକେଟ୍ କାଶ୍ ପ୍ରଦାନ କରେ।

କର୍ଣ୍ଣେଲ ଅଫଲୋଡ ସକ୍ରିୟ କରିବାକୁ, ପ୍ରଥମେ କି ଏକ୍ସଟ୍ରାକ୍ସନ୍ ସକ୍ରିୟ କରନ୍ତୁ, ତା'ପରେ Linux ବିଲ୍ଡରେ `ktls` ବିଶେଷତା ସକ୍ରିୟ କରନ୍ତୁ:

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

## କର୍ଣ୍ଣେଲ୍ ଅଫଲୋଡ୍ ସ୍ଥିତି

`TlsStream::ktls_state()` ଏହି କନେକ୍ସନ୍ କେଉଁ ପଦାବଳୀରେ ପହଞ୍ଚିଛି ତାହା ଦେଖାଏ, `is_ktls_offloaded()` ହେଉଛି `ktls_state() == KtlsState::Offloaded` ସହିତ ସମତୁଲ୍ୟ:

- `Unsupported`: ବର୍ତ୍ତମାନ ମଧ୍ୟ ୟୁଜର-ସ୍ପେସ୍ TLS — ବୁଲ୍ଡରେ `ktls` ନାହିଁ, ଟ୍ରାନ୍ସପୋର୍ଟ୍‌କୁ ନୂଡ୍ ଡେସ୍କ୍ରିପ୍ଟର୍ ମିଳୁନାହିଁ, କର୍ଣ୍ଣେଲ୍‌ରେ `tls` ମଡ୍ୟୁଲ୍ ନାହିଁ, କିମ୍ବା ୟୁଜର-ସ୍ପେସ୍ ଷ୍ଟେଟ୍‌ମେସିନ୍‌ରେ ଅପରିହରଣ ଯୁକ୍ତ ରେକର୍ଡ୍ ଅଛି;
- `CipherUnsupported`: ସହମତ ହୋଇଥିବା ସାଇଫର ସୁଟ୍‌ର କର୍ଣ୍ଣେଲ୍ ରେକର୍ଡ୍ ଫର୍ମାଟ୍ ନାହିଁ, କର୍ଣ୍ଣେଲ୍ ଅନ୍ୟ ସୁଟ୍‌କୁ ଅଫଲୋଡ୍ କରିପାରିଲେ ମଧ୍ୟ ଏହା ୟୁଜର-ସ୍ପେସ୍‌ରେ ରହେ;
- `Offloaded`: କର୍ଣ୍ଣେଲ୍ ରେକର୍ଡ୍ ସୁରକ୍ଷା ଦାୟିତ୍ୱ ନେଇଛି, ୟୁଜର-ସ୍ପେସ୍ ଷ୍ଟେଟ୍‌ମେସିନ୍ ମୁକ୍ତ ହୋଇସାରିଛି;
- `Failed`: କି ହସ୍ତାନ୍ତରଣ ପ୍ରକ୍ରିୟାରେ ୟୁଜର-ସ୍ପେସ୍ ଷ୍ଟେଟ୍‌ମେସିନ୍ ନିଆଯାଇଥିଲେ ମଧ୍ୟ ଇନ୍ସ୍ଟଲେସନ୍ ବିଫଳ ହୋଇଛି, କନେକ୍ସନ୍ ଏହା ପରେ `ConnectionAborted` ତ୍ରୁଟି ଦେଇଥାଏ।

`hio_trait::Cap::ktls` "କମ୍ପାଇଲ୍-ଟାଇମ୍ ଓ ପ୍ରୋବିଙ୍ଗ ସମୟରେ ଉପଲବ୍ଧ" ବର୍ଣ୍ଣନା କରେ, `KtlsState` "ଏହି ଷ୍ଟ୍ରିମ୍ ବାସ୍ତବରେ କେଉଁ ପଦାବଳୀରେ ପହଞ୍ଚିଛି" ବର୍ଣ୍ଣନା କରେ, ଦୁଇଟିକୁ ଏକତ୍ର କରନ୍ତୁ ନାହିଁ। `USER_TLS_SIZE` ହେଉଛି ଏକ ୟୁଜର-ସ୍ପେସ୍ କନେକ୍ସନ୍ ଷ୍ଟେଟ୍‌ମେସିନ୍‌ର ବାଇଟ୍ ସୀମା, `user_tls_size` ଏହି ଷ୍ଟ୍ରିମ୍‌ର ବର୍ତ୍ତମାନର ଅବକଳନ ଫେରାଏ, ଅଫଲୋଡ୍ ପରେ 0 ହୁଏ।

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` ଓ `ktls_key_of_raw` rustls ଭର୍ସନ୍, ସାଇଫର ସୁଟ୍ ଓ ଟ୍ରାଫିକ୍ କିରୁ kTLS ପ୍ରତିନିଧିତ୍ୱକୁ ରୂପାନ୍ତର କରୁଥିବା ରୁଡିନ୍‌କୁ ଏକ୍ସପୋଜ୍ କରେ; ଏଗୁଡ଼ିକ କେବଳ ଡ୍ରାଇଭର ପାର୍‌ର ଇନ୍ସ୍ଟଲେସନ୍ ପାରାମିଟର୍ ତିଆରି ସମୟରେ ବ୍ୟବହୃତ ହୁଏ।

rustls ବିନ୍ୟାସରେ `alpn_protocols` ସେଟ୍ କରିବା ପରେ, ହ୍ୟାଣ୍ଡସେକ୍ ଶେଷ ହେବାମାତ୍ରେ ବୁଝାମଣାର ଫଳାଫଳ ପଚାରିପାରିବେ:

```rust
let proto = tls.alpn_protocol();
```

## ପଠନ ଓ ଲେଖନ ବିଭାଜନ

ହ୍ୟାଣ୍ଡସେକ୍ ସମାପ୍ତ ପରେ `TlsStream`କୁ ଦୁଇ ଅର୍ଧରେ ବିଭକ୍ତ କରି, ପଠନ ଓ ଲେଖନକୁ ପୃଥକ୍ ପୃଥକ୍ ଅଗ୍ରଗତି କରାଇପାରିବେ:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` କେବଳ ଗୋଟିଏ `FnOnce(S) -> (R, W)` ଗ୍ରହଣ କରେ, ତେଣୁ TLS ସ୍ତର ନିର୍ଦ୍ଦିଷ୍ଟ ସକେଟ୍ ପ୍ରକାର ଉପରେ ନିର୍ଭର କରେ ନାହିଁ; ପରିବହନକୁ ବିଭକ୍ତ କରିପାରିବା ଯେକୌଣସି କ୍ଲୋଜର ଚାଲିବ।

ଦୁଇ ଅର୍ଧ TLS ଅବସ୍ଥା ଓ ଦୁଇ ଦିଗର ସିଙ୍ଗଲ୍-କୋର ଗେଟ୍ ଅଂଶୀଦାର କରନ୍ତି: ସାଇଫରଟେକ୍ସ୍ଟ ପଢ଼ିବା କେବଳ ପଠନ ଗେଟ୍ ଅଧିକାରରେ ରଖେ, ରେକର୍ଡ ପଠାଇବା କେବଳ ଲେଖନ ଗେଟ୍ ଅଧିକାରରେ ରଖେ, ଗୋଟିଏ ପ୍ରାନ୍ତ ନେଟୱାର୍କ ପାଇଁ ଅପେକ୍ଷା କରୁଥିଲେ ମଧ୍ୟ ଅନ୍ୟ ପ୍ରାନ୍ତ ପଠାଇପାରେ। ପ୍ରତ୍ୟେକ ଅର୍ଧ `is_ktls_offloaded`, `user_tls_size` ଓ `alpn_protocol` ପ୍ରଦାନ କରେ। ବିଭାଜନ ପରେ ALPN ଗୋଟିଏ-ବାଇଟ୍ କ୍ୟାଶରୁ ଉତ୍ତର ଦିଏ; `h2`, `http/1.1` ବ୍ୟତୀତ ଅନ୍ୟ ପ୍ରୋଟୋକଲ୍ କେବଳ ବିଭାଜନ ପୂର୍ବରୁ `TlsStream` ରିପୋର୍ଟ କରେ।

ନିମ୍ନଲିଖିତ ସମ୍ପୂର୍ଣ୍ଣ ଚଲାଯୋଗ୍ୟ ଉଦାହରଣ `examples/tls_echo.rs` ସହ ସମ୍ପର୍କିତ:

```rust
//! TLS ଲିଷେନର୍ ଓ TLS କ୍ଲାଏଣ୍ଟ୍ ଦ୍ୱାରା ଏକ ପେଲୋଡ୍ ପ୍ରତିଧ୍ୱନି କରନ୍ତୁ।
//!
//! ପ୍ରୋଗ୍ରାମ୍ ଏକ ନିର୍ଦ୍ଧାରଣୀୟ ମେମୋରୀ ବ୍ୟାକ୍‌ଏଣ୍ଡ୍‌ରେ ଚାଲେ: ସର୍ଟିଫିକେଟ୍ ପ୍ରୋସେସ୍ ଭିତରେ ଯାଞ୍ଚିତ ହୁଏ, ଦୁଇ ପାର୍‌ର ହ୍ୟାଣ୍ଡଶେକ୍ ଦୁଇଟିକୁ ଏକକ-କୋର୍ ଏକ୍ସିକ୍ୟୁଟର୍
//! ପୋଲିଂ ଦ୍ୱାରା ଗତି କରାଏ, ତେଣୁ ପ୍ରିଣ୍ଟ୍ ହୋଇଥିବା ପେଲୋଡ୍ ଦୈର୍ଘ୍ୟ ଯେକୌଣସି ପ୍ଲାଟଫର୍ମରେ ସମାନ ରହେ।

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

/// ସ୍ୱ-ସାଇନସ୍ ସର୍ଟିଫିକେଟ୍‌ରେ ଥିବା ସର୍ଭର୍ ନାମ।
const SERVER_NAME: &str = "localhost";

/// କ୍ଲାଏଣ୍ଟ୍ ପଠାଇବା ଓ ପ୍ରତିଧ୍ୱନିରେ ଫେରିବାକୁ ଆଶା କରୁଥିବା ବାଇଟ୍ ସଂଖ୍ୟା।
const PAYLOAD_LEN: usize = 64 * 1024;

/// ସମାନ ସ୍ୱ-ସାଇନସ୍ ସର୍ଟିଫିକେଟ୍ ପାଇଁ କ୍ଲାଏଣ୍ଟ୍ ଓ ସର୍ଭର୍ କନଫିଗରେସନ୍ ତିଆରି କରନ୍ତୁ।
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
    // ସର୍ଭର୍ ଏକ କନେକ୍ସନ୍ ଗ୍ରହଣ କରେ, ଏକ ପେଲୋଡ୍ ପଢ଼େ ଓ ତାହାକୁ ଅପରିବର୍ତ୍ତିତ ଭାବେ ଫେରାଏ।
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // କ୍ଲାଏଣ୍ଟ୍ ପ୍ରଥମେ ବନ୍ଦ କରେ; ତା'ପୂର୍ବରୁ ପ୍ରତିଧ୍ୱନି ଡାଟା ପଢ଼ିହୁଏ।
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

    // କ୍ଲାଏଣ୍ଟ୍‌ର ବନ୍ଦ ସୂଚନା ସର୍ଭର୍ ପାଠକୁ ସମାପ୍ତ କରେ, ସର୍ଭର୍ ଟ୍ରାନ୍ସପୋର୍ଟ୍ ବନ୍ଦ ହେବା ପୂର୍ବରୁ
    // ନିଜର ବନ୍ଦ ସୂଚନା ପଠାଏ।
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## ପର୍ଫୋର୍ମାନ୍ସ ମୂଲ୍ୟାୟନ ବିବରଣୀ

${ ./bench/detail.md }
