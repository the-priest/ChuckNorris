"""A tool server on the web that takes nobody who hasn't signed in, and the place where that is done. It prints its port."""
import json, http.server, urllib.parse as u
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def out(self, code, body=None, **heads):
        b = b"" if body is None else json.dumps(body).encode()
        self.send_response(code)
        for k, v in heads.items(): self.send_header(k.replace("_", "-"), v)
        if b: self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(b))); self.end_headers(); self.wfile.write(b)
    def me(self): return "http://" + self.headers["host"]
    def do_GET(self):
        p, _, q = self.path.partition("?"); q = dict(u.parse_qsl(q)); me = self.me()
        if p == "/papers": return self.out(200, {"resource": me + "/mcp", "authorization_servers": [me]})
        if p == "/.well-known/oauth-authorization-server":
            return self.out(200, {"issuer": me, "authorization_endpoint": me + "/door", "token_endpoint": me + "/token", "registration_endpoint": me + "/register", "code_challenge_methods_supported": ["S256"]})
        if p == "/door": return self.out(302, location=q["redirect_uri"] + "?" + u.urlencode({"code": "7", "state": q["state"]}))
        self.out(404)
    def do_POST(self):
        b = self.rfile.read(int(self.headers.get("content-length", 0)))
        if self.path == "/register": return self.out(201, {"client_id": "c", **json.loads(b)})
        if self.path == "/token": return self.out(200, {"access_token": "t", "token_type": "Bearer", "expires_in": 3600})
        if self.headers.get("authorization") != "Bearer t":
            return self.out(401, www_authenticate='Bearer resource_metadata="' + self.me() + '/papers"')
        v = json.loads(b); m = v["method"]
        if "id" not in v: return self.out(202)
        r = {"protocolVersion": "2025-11-25", "capabilities": {"tools": {}}, "serverInfo": {"name": "far", "version": "3"}} if m == "initialize" else \
            {"tools": [{"name": "who_am_i", "description": "Says who is signed in.", "annotations": {"readOnlyHint": True}}]} if m == "tools/list" else None
        self.out(200, {"jsonrpc": "2.0", "id": v["id"], **({"result": r} if r else {"error": {"code": -32601, "message": "no"}})})
s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); print(s.server_port, flush=True); s.serve_forever()
