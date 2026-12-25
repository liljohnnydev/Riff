use std::{
    collections::HashMap,
    env, fs,
    path::{Path, PathBuf},
    process::{exit, Command},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug)]
struct Token {
    text: String,
    line: usize,
    col: usize,
}
#[derive(Debug)]
struct Error {
    token: Token,
    message: String,
    help: String,
}
type R<T> = Result<T, Error>;
fn error(t: &Token, message: impl Into<String>, help: impl Into<String>) -> Error {
    Error {
        token: t.clone(),
        message: message.into(),
        help: help.into(),
    }
}
fn lex(source: &str) -> R<Vec<Token>> {
    let c: Vec<char> = source.chars().collect();
    let (mut i, mut line, mut col) = (0, 1, 1);
    let mut out = vec![];
    while i < c.len() {
        if c[i].is_whitespace() {
            if c[i] == '\n' {
                line += 1;
                col = 1;
            } else {
                col += 1;
            }
            i += 1;
            continue;
        }
        if c[i] == '/' && c.get(i + 1) == Some(&'/') {
            while i < c.len() && c[i] != '\n' {
                i += 1;
                col += 1;
            }
            continue;
        }
        let start = i;
        let t = Token {
            text: String::new(),
            line,
            col,
        };
        if c[i] == '"' {
            i += 1;
            while i < c.len() && c[i] != '"' {
                if c[i] == '\n' {
                    return Err(error(
                        &t,
                        "A string crosses a line.",
                        "Close the string; use \\n for a newline.",
                    ));
                }
                if c[i] == '\\' {
                    i += 1;
                    if i >= c.len() || !['n', 'r', 't', '\\', '"'].contains(&c[i]) {
                        return Err(error(
                            &t,
                            "Unknown string escape.",
                            "Use \\n, \\r, \\t, \\\\ or \\\".",
                        ));
                    }
                }
                i += 1;
            }
            if i == c.len() {
                return Err(error(
                    &t,
                    "The string has no closing quote.",
                    "Add a closing double quote.",
                ));
            }
            i += 1;
        } else if c[i].is_ascii_alphanumeric() || c[i] == '_' {
            i += 1;
            while i < c.len() && (c[i].is_ascii_alphanumeric() || c[i] == '_') {
                i += 1;
            }
        } else {
            let pair: String = c[i..(i + 2).min(c.len())].iter().collect();
            if [":=", "->", "==", "!=", "<=", ">=", "&&", "||"].contains(&pair.as_str()) {
                i += 2;
            } else if "(){}:;,+-*/%<>=!".contains(c[i]) {
                i += 1;
            } else {
                return Err(error(
                    &t,
                    format!("Unexpected character '{}'.", c[i]),
                    "Use an identifier, literal, or supported operator.",
                ));
            }
        }
        let text: String = c[start..i].iter().collect();
        col += i - start;
        out.push(Token { text, ..t });
    }
    out.push(Token {
        text: "<eof>".into(),
        line,
        col,
    });
    Ok(out)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Type {
    Int,
    Bool,
    Str,
    Void,
}
impl Type {
    fn c(self) -> &'static str {
        match self {
            Self::Int => "int64_t",
            Self::Bool => "bool",
            Self::Str => "const char*",
            Self::Void => "void",
        }
    }
}
struct Expr {
    code: String,
    ty: Type,
}
struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    scopes: Vec<HashMap<String, Type>>,
    return_type: Type,
    block_returns: bool,
    functions: HashMap<String, (Vec<Type>, Type)>,
}
impl Parser {
    fn token(&self) -> &Token {
        &self.tokens[self.pos]
    }
    fn at(&self, s: &str) -> bool {
        self.token().text == s
    }
    fn take(&mut self, s: &str) -> bool {
        if self.at(s) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn expect(&mut self, s: &str) -> R<()> {
        if self.take(s) {
            Ok(())
        } else {
            Err(error(
                self.token(),
                format!("Expected '{s}', found '{}'.", self.token().text),
                format!("Insert '{s}' here."),
            ))
        }
    }
    fn name(&mut self) -> R<String> {
        let t = self.token().clone();
        if t.text
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && ![
                "task", "fn", "let", "if", "else", "while", "return", "true", "false", "import",
            ]
            .contains(&t.text.as_str())
        {
            self.pos += 1;
            Ok(t.text)
        } else {
            Err(error(
                &t,
                "Expected a name.",
                "Use letters, digits and underscores; start with a letter.",
            ))
        }
    }
    fn ty(&mut self) -> R<Type> {
        let ty = match self.token().text.as_str() {
            "int" => Type::Int,
            "bool" => Type::Bool,
            "str" => Type::Str,
            "void" => Type::Void,
            _ => {
                return Err(error(
                    self.token(),
                    "Unknown type.",
                    "Use int, bool, str, or void.",
                ))
            }
        };
        self.pos += 1;
        Ok(ty)
    }
    fn lookup(&self, n: &str) -> Option<Type> {
        self.scopes.iter().rev().find_map(|s| s.get(n).copied())
    }
    fn expr(&mut self, min: u8) -> R<Expr> {
        let t = self.token().clone();
        let mut left = if self.take("(") {
            let v = self.expr(0)?;
            self.expect(")")?;
            Expr {
                code: format!("({})", v.code),
                ..v
            }
        } else if self.take("!") {
            let v = self.expr(7)?;
            if v.ty != Type::Bool {
                return Err(error(
                    &t,
                    "'!' needs a boolean.",
                    "Compare the value first.",
                ));
            }
            Expr {
                code: format!("(!{})", v.code),
                ty: Type::Bool,
            }
        } else if self.take("-") {
            let v = self.expr(7)?;
            if v.ty != Type::Int {
                return Err(error(
                    &t,
                    "Negation needs an integer.",
                    "Use an int expression.",
                ));
            }
            Expr {
                code: format!("riff_sub(0, {})", v.code),
                ty: Type::Int,
            }
        } else if t.text.starts_with('"') {
            self.pos += 1;
            Expr {
                code: t.text.clone(),
                ty: Type::Str,
            }
        } else if t.text == "true" || t.text == "false" {
            self.pos += 1;
            Expr {
                code: t.text.clone(),
                ty: Type::Bool,
            }
        } else if t.text.bytes().next().is_some_and(|c| c.is_ascii_digit()) {
            self.pos += 1;
            let n = t.text.parse::<i64>().map_err(|_| {
                error(
                    &t,
                    "Invalid or oversized integer.",
                    "Use an integer between 0 and 9223372036854775807.",
                )
            })?;
            Expr {
                code: format!("INT64_C({n})"),
                ty: Type::Int,
            }
        } else {
            let n = self.name()?;
            if self.take("(") {
                let mut args = vec![];
                if !self.at(")") {
                    loop {
                        args.push(self.expr(0)?);
                        if !self.take(",") {
                            break;
                        }
                    }
                }
                self.expect(")")?;
                let (params, ret) = self.functions.get(&n).cloned().ok_or_else(|| {
                    error(
                        &t,
                        format!("Unknown function '{n}'."),
                        "Declare the function before using it.",
                    )
                })?;
                if args.iter().map(|a| a.ty).collect::<Vec<_>>() != params {
                    return Err(error(
                        &t,
                        format!("Arguments do not match '{n}'. Expected {params:?}."),
                        "Match the number and types of the function parameters.",
                    ));
                }
                Expr {
                    code: format!(
                        "riff_{n}({})",
                        args.iter()
                            .map(|a| a.code.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    ty: ret,
                }
            } else {
                let ty = self.lookup(&n).ok_or_else(|| {
                    error(
                        &t,
                        format!("'{n}' has not been declared."),
                        format!("Declare it with '{n} := value' before using it."),
                    )
                })?;
                Expr {
                    code: format!("v_{n}"),
                    ty,
                }
            }
        };
        loop {
            let op = self.token().clone();
            let prec = match op.text.as_str() {
                "||" => 1,
                "&&" => 2,
                "==" | "!=" => 3,
                "<" | ">" | "<=" | ">=" => 4,
                "+" | "-" => 5,
                "*" | "/" | "%" => 6,
                _ => 0,
            };
            if prec == 0 || prec < min {
                break;
            }
            self.pos += 1;
            let right = self.expr(prec + 1)?;
            if left.ty != right.ty || left.ty == Type::Void {
                return Err(error(
                    &op,
                    "These operands have incompatible types.",
                    "Use values of the same type; conversions are explicit.",
                ));
            }
            let ty = if prec <= 4 { Type::Bool } else { Type::Int };
            if (prec == 1 || prec == 2) && left.ty != Type::Bool
                || prec >= 4 && left.ty != Type::Int
            {
                return Err(error(
                    &op,
                    "This operator does not support these values.",
                    "Use integers for arithmetic and ordering, booleans for logical operations.",
                ));
            }
            let code = if left.ty == Type::Str {
                format!("(strcmp({}, {}) {} 0)", left.code, right.code, op.text)
            } else if prec >= 5 {
                let f = match op.text.as_str() {
                    "+" => "add",
                    "-" => "sub",
                    "*" => "mul",
                    "/" => "div",
                    _ => "mod",
                };
                format!("riff_{f}({}, {})", left.code, right.code)
            } else {
                format!("({} {} {})", left.code, op.text, right.code)
            };
            left = Expr { code, ty };
        }
        Ok(left)
    }
    fn block(&mut self) -> R<String> {
        self.expect("{")?;
        self.scopes.push(HashMap::new());
        let mut code = String::from("{\n");
        let mut returns = false;
        while !self.at("}") {
            if self.at("<eof>") {
                return Err(error(
                    self.token(),
                    "This block is not closed.",
                    "Add '}' at the end of the block.",
                ));
            }
            returns = self.at("return");
            code.push_str(&format!("riff_line = {};\n", self.token().line));
            code.push_str(&self.statement()?);
            self.take(";");
        }
        self.expect("}")?;
        self.scopes.pop();
        self.block_returns = returns;
        code.push_str("}\n");
        Ok(code)
    }
    fn statement(&mut self) -> R<String> {
        let t = self.token().clone();
        if self.take("if") || self.take("while") {
            let condition = self.expr(0)?;
            if condition.ty != Type::Bool {
                return Err(error(
                    &t,
                    "A condition must be bool.",
                    "Use a comparison such as count > 0.",
                ));
            }
            let body = self.block()?;
            let mut s = format!("{} ({}) {body}", t.text, condition.code);
            if t.text == "if" && self.take("else") {
                s.push_str("else ");
                s.push_str(&self.block()?);
            }
            return Ok(s);
        }
        if self.take("return") {
            if self.return_type == Type::Void {
                return Ok("return;\n".into());
            }
            let value = self.expr(0)?;
            if value.ty != self.return_type {
                return Err(error(
                    &t,
                    "Return type does not match the function.",
                    "Return a value of the declared type.",
                ));
            }
            return Ok(format!("return {};\n", value.code));
        }
        if self.take("say") {
            let value = self.expr(0)?;
            return Ok(match value.ty {
                Type::Str => format!("puts({});\n", value.code),
                Type::Int => format!("printf(\"%\" PRId64 \"\\n\", {});\n", value.code),
                Type::Bool => format!("puts({} ? \"true\" : \"false\");\n", value.code),
                Type::Void => {
                    return Err(error(
                        &t,
                        "A void function has no value to print.",
                        "Call the function as a statement.",
                    ))
                }
            });
        }
        if self.take("guard") {
            let value = self.expr(0)?;
            if value.ty != Type::Bool {
                return Err(error(
                    &t,
                    "A guard requires a boolean.",
                    "Use a comparison that describes the required condition.",
                ));
            }
            return Ok(format!(
                "if (!({})) riff_fail(\"Guard failed at line {}\");\n",
                value.code, t.line
            ));
        }
        if self
            .tokens
            .get(self.pos + 1)
            .is_some_and(|t| t.text == ":=" || t.text == "=")
        {
            let name = self.name()?;
            let declare = self.take(":=");
            if !declare {
                self.expect("=")?;
            }
            let value = self.expr(0)?;
            if value.ty == Type::Void {
                return Err(error(
                    &t,
                    "Cannot store a void result.",
                    "Call this function without assigning its result.",
                ));
            }
            if declare {
                if self.scopes.last().unwrap().contains_key(&name) {
                    return Err(error(
                        &t,
                        "This name is already declared in this scope.",
                        "Use '=' to change its value.",
                    ));
                }
                self.scopes
                    .last_mut()
                    .unwrap()
                    .insert(name.clone(), value.ty);
                Ok(format!("{} v_{name} = {};\n", value.ty.c(), value.code))
            } else {
                if self.lookup(&name) != Some(value.ty) {
                    return Err(error(
                        &t,
                        "Assignment does not match a declared variable.",
                        "Declare the variable first and keep its type consistent.",
                    ));
                }
                Ok(format!("v_{name} = {};\n", value.code))
            }
        } else {
            let value = self.expr(0)?;
            Ok(format!("{};\n", value.code))
        }
    }
    fn program(&mut self) -> R<String> {
        let mut out = String::from(RUNTIME);
        let mut main = false;
        while !self.at("<eof>") {
            let t = self.token().clone();
            let task = self.take("task");
            if !task {
                self.expect("fn")?;
            }
            let name = self.name()?;
            if task && name != "main" {
                return Err(error(
                    &t,
                    "Only 'task main' is an entry point.",
                    "Use 'fn' for reusable functions.",
                ));
            }
            if self.functions.contains_key(&name) || task && main {
                return Err(error(
                    &t,
                    "This function is already defined.",
                    "Choose a unique function name.",
                ));
            }
            let mut params = vec![];
            let mut scope = HashMap::new();
            if !task {
                self.expect("(")?;
                if !self.at(")") {
                    loop {
                        let n = self.name()?;
                        self.expect(":")?;
                        let ty = self.ty()?;
                        if ty == Type::Void || scope.insert(n.clone(), ty).is_some() {
                            return Err(error(
                                &t,
                                "Invalid or duplicate parameter.",
                                "Give each parameter a unique name and a non-void type.",
                            ));
                        }
                        params.push((n, ty));
                        if !self.take(",") {
                            break;
                        }
                    }
                }
                self.expect(")")?;
            }
            let ret = if self.take("->") {
                self.ty()?
            } else {
                Type::Void
            };
            if task && ret != Type::Void {
                return Err(error(
                    &t,
                    "The main task cannot declare a return type.",
                    "Remove the return type.",
                ));
            }
            self.functions.insert(
                name.clone(),
                (params.iter().map(|(_, t)| *t).collect(), ret),
            );
            self.return_type = ret;
            self.scopes.push(scope);
            let body = self.block()?;
            self.scopes.pop();
            if ret != Type::Void && !self.block_returns {
                return Err(error(
                    &t,
                    "This function may finish without returning a value.",
                    "End the function body with a return statement.",
                ));
            }
            if task {
                main = true;
                out.push_str(&format!("static void riff_entry(void) {body}\nint main(void) {{ riff_entry(); return 0; }}\n"));
            } else {
                out.push_str(&format!(
                    "{} riff_{name}({}) {body}",
                    ret.c(),
                    if params.is_empty() {
                        "void".into()
                    } else {
                        params
                            .iter()
                            .map(|(n, t)| format!("{} v_{n}", t.c()))
                            .collect::<Vec<_>>()
                            .join(", ")
                    }
                ));
            }
        }
        if !main {
            return Err(error(
                self.token(),
                "No entry point was found.",
                "Add 'task main { ... }'.",
            ));
        }
        Ok(out)
    }
}

const RUNTIME: &str = r#"
#include <stdio.h>
#include <stdint.h>
#include <inttypes.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <limits.h>
#include <time.h>
static int riff_line=1;
static void riff_fail(const char *message) { time_t now=time(NULL); struct tm *t=gmtime(&now); fprintf(stderr,"%02d:%02d:%02d UTC · error R200 · %s\nsource line %d\n\nCheck the values supplied to this operation.\n",t->tm_hour,t->tm_min,t->tm_sec,message,riff_line); exit(1); }
static int64_t riff_add(int64_t a,int64_t b) { if ((b>0 && a>INT64_MAX-b)||(b<0 && a<INT64_MIN-b)) riff_fail("Integer addition overflow"); return a+b; }
static int64_t riff_sub(int64_t a,int64_t b) { if ((b<0 && a>INT64_MAX+b)||(b>0 && a<INT64_MIN+b)) riff_fail("Integer subtraction overflow"); return a-b; }
static int64_t riff_mul(int64_t a,int64_t b) { if (a && b && ((a>0 && b>0 && a>INT64_MAX/b)||(a>0 && b<0 && b<INT64_MIN/a)||(a<0 && b>0 && a<INT64_MIN/b)||(a<0 && b<0 && a<INT64_MAX/b))) riff_fail("Integer multiplication overflow"); return a*b; }
static int64_t riff_div(int64_t a,int64_t b) { if (!b || (a==INT64_MIN && b==-1)) riff_fail("Invalid integer division"); return a/b; }
static int64_t riff_mod(int64_t a,int64_t b) { if (!b || (a==INT64_MIN && b==-1)) riff_fail("Invalid integer remainder"); return a%b; }
static int64_t riff_len(const char *s) { return (int64_t)strlen(s); }
static bool riff_exists(const char *p) { FILE *f=fopen(p,"rb"); if (!f) return false; fclose(f); return true; }
static void riff_write(const char *p,const char *s) { FILE *f=fopen(p,"wb"); if (!f) riff_fail("Cannot open output file"); size_t n=strlen(s); bool ok=fwrite(s,1,n,f)==n; if (fclose(f)!=0 || !ok) riff_fail("Cannot write output file"); }
static int64_t riff_shell(const char *s) { return system(s); }
static const char *riff_env(const char *s) { const char *v=getenv(s); return v?v:""; }
#ifdef _WIN32
#include <winsock2.h>
#include <windows.h>
typedef SOCKET riff_socket;
#define RIFF_BAD INVALID_SOCKET
#define riff_close closesocket
static void riff_sleep(int64_t ms) { if(ms<0 || ms>2147483647) riff_fail("Sleep duration is out of range"); Sleep((DWORD)ms); }
#else
#include <unistd.h>
#include <sys/socket.h>
#include <netinet/in.h>
#include <sys/select.h>
typedef int riff_socket;
#define RIFF_BAD -1
#define riff_close close
static void riff_sleep(int64_t ms) { if(ms<0 || ms>2147483647) riff_fail("Sleep duration is out of range"); struct timeval t={ms/1000,(ms%1000)*1000}; select(0,NULL,NULL,NULL,&t); }
#endif
static void riff_send(riff_socket client,const char *data,size_t length) {
    while(length) { int n=send(client,data,(int)(length>1048576?1048576:length),0); if(n<=0) return; data+=n;length-=(size_t)n; }
}
static void riff_serve(int64_t port,const char *body) {
    if(port<1 || port>65535) riff_fail("Port must be between 1 and 65535");
#ifdef _WIN32
    WSADATA w; if(WSAStartup(MAKEWORD(2,2),&w)) riff_fail("Cannot initialize Windows networking");
#endif
    riff_socket server=socket(AF_INET,SOCK_STREAM,0);
    if(server==RIFF_BAD) riff_fail("Cannot create listening socket");
    struct sockaddr_in address; memset(&address,0,sizeof(address));
    address.sin_family=AF_INET; address.sin_addr.s_addr=htonl(INADDR_LOOPBACK); address.sin_port=htons((unsigned short)port);
    if(bind(server,(struct sockaddr*)&address,sizeof(address)) || listen(server,16)) { riff_close(server);riff_fail("Cannot listen; the port may already be in use"); }
    printf("Riff listening on http://127.0.0.1:%" PRId64 "\n",port);fflush(stdout);
    for(;;) {
        riff_socket client=accept(server,NULL,NULL);if(client==RIFF_BAD) continue;
#ifdef _WIN32
        DWORD timeout=3000;setsockopt(client,SOL_SOCKET,SO_RCVTIMEO,(const char*)&timeout,sizeof(timeout));
        setsockopt(client,SOL_SOCKET,SO_SNDTIMEO,(const char*)&timeout,sizeof(timeout));
#else
        struct timeval timeout={3,0};setsockopt(client,SOL_SOCKET,SO_RCVTIMEO,&timeout,sizeof(timeout));
        setsockopt(client,SOL_SOCKET,SO_SNDTIMEO,&timeout,sizeof(timeout));
#endif
        char request[4096];int n=recv(client,request,sizeof(request)-1,0);
        if(n>0) {
            request[n]=0;
            if(n>=4 && !strncmp(request,"GET ",4)) {
                char headers[256];int size=snprintf(headers,sizeof(headers),"HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: %zu\r\nConnection: close\r\n\r\n",strlen(body));
                riff_send(client,headers,(size_t)size);riff_send(client,body,strlen(body));
            } else {const char *r="HTTP/1.1 405 Method Not Allowed\r\nAllow: GET\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";riff_send(client,r,strlen(r));}
        }
        riff_close(client);
    }
}
"#;

fn compile(source: &str) -> R<String> {
    let mut functions = HashMap::new();
    functions.insert("len".into(), (vec![Type::Str], Type::Int));
    functions.insert("exists".into(), (vec![Type::Str], Type::Bool));
    functions.insert("write".into(), (vec![Type::Str, Type::Str], Type::Void));
    functions.insert("shell".into(), (vec![Type::Str], Type::Int));
    functions.insert("env".into(), (vec![Type::Str], Type::Str));
    functions.insert("sleep".into(), (vec![Type::Int], Type::Void));
    functions.insert("serve".into(), (vec![Type::Int, Type::Str], Type::Void));
    Parser {
        tokens: lex(source)?,
        pos: 0,
        scopes: vec![],
        return_type: Type::Void,
        block_returns: false,
        functions,
    }
    .program()
}
fn json(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
fn diagnostic(file: &str, source: &str, e: Error, structured: bool) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs() % 86400;
    let time = format!(
        "{:02}:{:02}:{:02}.{:03} UTC",
        secs / 3600,
        secs / 60 % 60,
        secs % 60,
        now.subsec_millis()
    );
    if structured {
        eprintln!("{{\"code\":\"R100\",\"time\":{},\"file\":{},\"line\":{},\"column\":{},\"message\":{},\"recommendation\":{}}}",json(&time),json(file),e.token.line,e.token.col,json(&e.message),json(&e.help));
    } else {
        eprintln!(
            "{time} · error R100 · {}\n{file}:{}:{}\n",
            e.message, e.token.line, e.token.col
        );
        if let Some(line) = source.lines().nth(e.token.line - 1) {
            eprintln!(
                "{} | {line}\n    {}^",
                e.token.line,
                " ".repeat(e.token.col - 1)
            );
        }
        eprintln!("\n{}\n", e.help);
    }
}
fn main() {
    if let Err(e) = cli() {
        eprintln!("riff: {e}");
        exit(1);
    }
}
fn cli() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    if cmd == "version" || cmd == "--version" {
        println!("riff 0.1.0");
        return Ok(());
    }
    if cmd == "help" || cmd == "--help" {
        println!("Riff 0.1.0\n  riff check <file> [--json]\n  riff build <file> [--release]\n  riff run <file>\n  riff init <directory>\n  riff add <owner/repo> <40-character commit>\n  riff store\nNative builds require GCC on PATH. Semicolons are optional.");
        return Ok(());
    }
    if cmd == "init" {
        let dir = args.get(1).ok_or("Provide a new project directory.")?;
        if Path::new(dir).exists() {
            return Err("Destination already exists.".into());
        }
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        fs::write(
            Path::new(dir).join("main.riff"),
            "task main {\n    say \"Hello from Riff\"\n}\n",
        )
        .map_err(|e| e.to_string())?;
        fs::write(
            Path::new(dir).join("riff.lock"),
            "# Riff dependencies: alias repository commit\n",
        )
        .map_err(|e| e.to_string())?;
        println!("Created {dir}");
        return Ok(());
    }
    if cmd == "store" {
        println!("Riff library store\n\nriff-math — Integer minimum, maximum and clamp\n  riff add liljohnnydev/riff-math aa6fd7553301c79ed942e212dc292d06b6e8cad6\n\nCatalog: https://github.com/liljohnnydev/Riff/tree/main/store\nLibraries are source code. Review them before importing.");
        return Ok(());
    }
    if cmd == "add" {
        return add_package(&args);
    }
    if !["check", "build", "run"].contains(&cmd) {
        return Err(format!("Unknown command '{cmd}'. Run riff help."));
    }
    let file = args.get(1).ok_or("Provide a .riff source file.")?;
    let source = fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    let expanded = expand(&source, Path::new(file).parent().unwrap_or(Path::new(".")))?;
    let code = match compile(&expanded) {
        Ok(c) => c,
        Err(e) => {
            diagnostic(file, &expanded, e, args.iter().any(|a| a == "--json"));
            exit(1)
        }
    };
    if cmd == "check" {
        if !args.iter().any(|a| a == "--json") {
            println!("Checked {file}");
        }
        return Ok(());
    }
    let dir = PathBuf::from(".riff/build");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let cfile = dir.join("program.c");
    fs::write(&cfile, code).map_err(|e| e.to_string())?;
    let output = dir.join(if cfg!(windows) {
        "program.exe"
    } else {
        "program"
    });
    let mut native = Command::new("gcc");
    native
        .arg(&cfile)
        .args([
            "-std=c11",
            "-Werror=return-type",
            "-Werror=implicit-function-declaration",
        ])
        .arg(if args.iter().any(|a| a == "--release") {
            "-O2"
        } else {
            "-O0"
        })
        .arg("-o")
        .arg(&output);
    if cfg!(windows) {
        native.arg("-lws2_32");
    }
    let status = native.status().map_err(|_| {
        "GCC was not found. Install MSYS2 UCRT64 GCC and add its bin directory to PATH."
    })?;
    if !status.success() {
        return Err("Native compilation failed; inspect the compiler output above.".into());
    }
    if cmd == "run" {
        let status = Command::new(fs::canonicalize(&output).map_err(|e| e.to_string())?)
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() {
            exit(status.code().unwrap_or(1));
        }
    } else {
        println!("Built {}", output.display());
    }
    Ok(())
}
fn add_package(args: &[String]) -> Result<(), String> {
    let repo = args.get(1).ok_or("Provide owner/repo.")?;
    let commit = args
        .get(2)
        .ok_or("Provide a full 40-character commit SHA.")?;
    let parts: Vec<_> = repo.split('/').collect();
    if parts.len() != 2
        || parts.iter().any(|s| {
            s.is_empty()
                || !s
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
                || *s == "."
                || *s == ".."
        })
    {
        return Err("Use a GitHub owner/repository name.".into());
    }
    if commit.len() != 40 || !commit.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Pin dependencies to a full 40-character commit SHA.".into());
    }
    let dest = PathBuf::from(".riff/packages").join(parts[1]);
    if dest.exists() {
        return Err("Package directory already exists; choose an unused package name.".into());
    }
    fs::create_dir_all(dest.parent().unwrap()).map_err(|e| e.to_string())?;
    for mut command in [
        {
            let mut c = Command::new("git");
            c.args(["init", "--quiet"]).arg(&dest);
            c
        },
        {
            let mut c = Command::new("git");
            c.arg("-C").arg(&dest).args([
                "-c",
                "core.hooksPath=",
                "fetch",
                "--depth",
                "1",
                &format!("https://github.com/{repo}.git"),
                commit,
            ]);
            c
        },
        {
            let mut c = Command::new("git");
            c.arg("-C").arg(&dest).args([
                "-c",
                "core.hooksPath=",
                "checkout",
                "--detach",
                "FETCH_HEAD",
            ]);
            c
        },
    ] {
        if !command.status().map_err(|e| e.to_string())?.success() {
            return Err("Git package fetch failed. Remove the incomplete package directory before retrying.".into());
        }
    }
    if !dest.join("lib.riff").is_file() {
        return Err("Package must contain lib.riff. No install scripts were run.".into());
    }
    use std::io::Write;
    let mut lock = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("riff.lock")
        .map_err(|e| e.to_string())?;
    writeln!(lock, "{} {} {}", parts[1], repo, commit).map_err(|e| e.to_string())?;
    println!("Installed {} at {}. No install scripts ran.", repo, commit);
    Ok(())
}
fn expand(source: &str, root: &Path) -> Result<String, String> {
    let mut out = String::new();
    for line in source.lines() {
        if let Some(name) = line.trim().strip_prefix("import ") {
            let name = name.trim().trim_end_matches(';').trim_matches('"');
            if name.is_empty()
                || !name
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
            {
                return Err("Import must name a package installed with riff add.".into());
            }
            let path = root.join(".riff/packages").join(name).join("lib.riff");
            let lib = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            if lib.lines().any(|l| l.trim().starts_with("import ")) {
                return Err("Nested package imports are not supported in 0.1.".into());
            }
            out.push_str(&lib);
            out.push('\n');
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hello_compiles() {
        assert!(compile(include_str!("../examples/hello.riff")).is_ok());
    }
    #[test]
    fn bad_assignment_fails() {
        let e = compile("task main { n := 1 n = \"bad\" }").unwrap_err();
        assert!(e.message.contains("Assignment"));
    }
    #[test]
    fn missing_return_fails() {
        assert!(compile("fn f() -> int { say 1 } task main {}").is_err());
    }
    #[test]
    fn undeclared_name_fails() {
        assert!(compile("task main { say missing }").is_err());
    }
    #[test]
    fn bad_argument_fails() {
        assert!(compile("task main { say len(1) }").is_err());
    }
    #[test]
    fn non_boolean_condition_fails() {
        assert!(compile("task main { if 1 { say 2 } }").is_err());
    }
    #[test]
    fn unclosed_string_fails() {
        assert!(compile("task main { say \"oops }").is_err());
    }
    #[test]
    fn scope_does_not_escape() {
        assert!(compile("task main { if true { x := 1 } say x }").is_err());
    }
    #[test]
    fn recursion_compiles() {
        assert!(compile(
            "fn f(n: int) -> int { if n == 0 { return 0 } return f(n - 1) } task main { say f(2) }"
        )
        .is_ok());
    }
    #[test]
    fn json_escapes_control_characters() {
        assert_eq!(json("a\n\"b"), "\"a\\n\\\"b\"");
    }
}
