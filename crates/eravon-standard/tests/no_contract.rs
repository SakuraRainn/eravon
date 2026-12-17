use eravon_chain::endpoints::Table;
use eravon_chain::fault::R;
use eravon_chain::seam::Url;
use eravon_chain::transport::{Answer, Transport};

#[derive(Clone)]
struct NoCode;

impl NoCode {
    fn answer_one(&self, _url: &Url, body: &[u8]) -> R<Answer> {
        let ask = String::from_utf8_lossy(body);
        let id = ask.split("\"id\":").nth(1).and_then(|s| s.split(|c: char| !c.is_ascii_digit()).next()).unwrap_or("1").to_string();
        let result = if ask.contains("eth_chainId") {
            "\"0x1\"".to_string()
        } else if ask.contains("eth_blockNumber") {
            "\"0x10\"".to_string()
        } else if ask.contains("eth_getBlockByNumber") {
            "{\"number\":\"0x10\",\"timestamp\":\"0x64\",\"hash\":\"0x0000000000000000000000000000000000000000000000000000000000000010\"}".to_string()
        } else {
            "\"0x\"".to_string()
        };
        Ok(Answer { status: 200, location: None, body: format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{result}}}").into_bytes() })
    }
}

impl Transport for NoCode {
    fn post(&self, url: &Url, body: &[u8]) -> R<Answer> {
        eravon_chain::ask::each_question(body, |b| self.answer_one(url, b))
    }
}

#[test]
fn a_balance_read_at_an_address_with_no_contract_says_so_in_plain_words() {
    let table = Table::new(1, vec!["http://127.0.0.1:1".into()]).expect("a table");
    let token = "0x00000000000000000000000000000000000000c0";
    let got = eravon_standard::chain::erc20_balance(&NoCode, &table, token, "0x00000000000000000000000000000000000000b0");
    let Err(f) = got else { panic!("no contract, no balance: {got:?}") };
    let said = f.detail();
    assert!(said.contains(token) && said.contains("没有合约") && said.contains("请核对"), "victim: one who added a coin at a wrong address, told of bytes and words instead: {said}");
}
