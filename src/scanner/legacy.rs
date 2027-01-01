use super::{ scan, Token };

pub fn scan_legacy(source: &str) -> Result<Vec<Token>, String> {
    let mut tokens = scan(source)?;

    for token in &mut tokens {
        let name = match token {
            Token::Sub => "SUB",
            Token::Function => "FUNCTION",
            Token::Call => "CALL",
            Token::Block => "BLOCK",
            Token::Const => "CONST",
            Token::True => "TRUE",
            Token::False => "FALSE",
            Token::Type => "TYPE",
            Token::Struct => "STRUCT",
            Token::Module => "MODULE",
            Token::Import => "IMPORT",
            Token::Class => "CLASS",
            Token::New => "NEW",
            Token::Property => "PROPERTY",
            Token::Set => "SET",
            Token::Event => "EVENT",
            Token::AddHandler => "ADDHANDLER",
            Token::RemoveHandler => "REMOVEHANDLER",
            Token::RaiseEvent => "RAISEEVENT",
            Token::AddressOf => "ADDRESSOF",
            Token::Try => "TRY",
            Token::Catch => "CATCH",
            Token::Finally => "FINALLY",
            Token::Throw => "THROW",
            Token::Dictionary => "DICTIONARY",
            _ => {
                continue;
            }
        };

        *token = Token::Ident(name.to_string());
    }

    Ok(tokens)
}
