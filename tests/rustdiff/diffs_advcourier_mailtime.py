"""The e-mail's time in all against the v0.6.26 tag: `channels.mail` against a loopback SMTP server that
answers every command at once but one - the second EHLO (after STARTTLS) or QUIT trickled a line every 0.1 s for 6 s,
or nothing at all after the greeting - with MAIL_SECONDS at 1 s, as test_advanced_courier_mail_tls_time's server holds
it. Both sides must say the same (a timeout, or "2xx" with QUIT cut) and end inside 3 s, each case a few times over: a cut
that holds only most of the time fails here.

The reference's clock closes the socket's handle (http._Whole, A7), so a read waiting returns at once. car-adv's wire
waited on a timer thread's shutdown, which on Windows waits for the read in progress: the silent server held it 10 s
every time, and a trickle sometimes its whole 6 s. Fixed by a deadline the stream itself keeps (smtp::Timed).

STARTTLS is taken by a stand-in context that wraps without TLS (the reference) and by car-adv's loopback wire, which
is plain. Nothing reaches the network: both servers bind 127.0.0.1.

What the session says for this PC is compared once, by itself: smtplib gives its name, car-adv the address literal
[127.0.0.1] (intended.json, "mail-greeting-names-no-pc").

    python -X utf8 tests/rustdiff/run.py --build --reference v0.6.26 --reference-python bundled -k diffs_advcourier_mailtime
"""
from __future__ import annotations

from rustdiff import advcourier

MAILTIME = r'''
import smtplib, time
from unittest.mock import patch
SETTINGS = {"host": "mail.example.invalid", "port": 587, "user": "example", "password": "example-password",
            "from": "example@example.invalid", "to": "example@example.invalid"}

class SlowReplyServer:
    def __init__(self, slow):
        self.slow = slow
        self.stopped = threading.Event()
        self.greeted = []
        self.server = socket.create_server(("127.0.0.1", 0))
        self.port = self.server.getsockname()[1]
        threading.Thread(target=self._serve, daemon=True).start()

    def _serve(self):
        self.server.settimeout(0.2)
        while not self.stopped.is_set():
            try:
                client, _address = self.server.accept()
            except OSError:
                continue
            threading.Thread(target=self._answer, args=(client,), daemon=True).start()

    def _trickle(self, client, code):
        ends = time.monotonic() + 6.0
        while time.monotonic() < ends and not self.stopped.is_set():
            client.sendall(b"%d-still answering\r\n" % code)
            time.sleep(0.1)

    def _answer(self, client):
        tls = False
        try:
            reader = client.makefile("rb")
            client.sendall(b"220 hello\r\n")
            if self.slow == "silent":
                self.stopped.wait(12)
                return
            while not self.stopped.is_set():
                line = reader.readline()
                if not line:
                    return
                verb = line.split(b" ", 1)[0].strip().upper()
                if verb in (b"EHLO", b"HELO"):
                    self.greeted.append(line.decode("ascii").strip())
                    if tls and self.slow == "ehlo_after_tls":
                        self._trickle(client, 250)
                    client.sendall(b"250-hello\r\n250 AUTH PLAIN\r\n" if tls else b"250-hello\r\n250 STARTTLS\r\n")
                elif verb == b"STARTTLS":
                    client.sendall(b"220 go ahead\r\n")
                    tls = True
                elif verb == b"AUTH":
                    client.sendall(b"235 accepted\r\n")
                elif verb in (b"MAIL", b"RCPT"):
                    client.sendall(b"250 ok\r\n")
                elif verb == b"DATA":
                    client.sendall(b"354 go on\r\n")
                    while reader.readline() not in (b".\r\n", b""):
                        pass
                    client.sendall(b"250 queued\r\n")
                elif verb == b"QUIT":
                    if self.slow == "quit":
                        self._trickle(client, 221)
                    client.sendall(b"221 bye\r\n")
                    return
                else:
                    client.sendall(b"250 ok\r\n")
        except OSError:
            pass
        finally:
            client.close()

    def stop(self):
        self.stopped.set()
        self.server.close()

class _Context:
    def wrap_socket(self, sock, server_hostname=None, **keywords):
        timeout = sock.gettimeout()
        wrapped = socket.socket(fileno=sock.detach())
        wrapped.settimeout(timeout)
        return wrapped

def timed(slow, whole):
    server = SlowReplyServer(slow)
    real, port = socket.create_connection, server.port
    def to_loopback(address, timeout=None, source_address=None, **keywords):
        return real(("127.0.0.1", port), timeout)
    try:
        with patch.object(smtplib.socket, "create_connection", to_loopback), \
                patch.object(http, "context", lambda: _Context()), patch.object(channels, "MAIL_SECONDS", whole):
            started = time.monotonic()
            try:
                said = channels.mail(SETTINGS, "test", "words")
            except http.Failed as exc:
                said = {"failed": exc.word}
            return {"said": said, "under": time.monotonic() - started < 3.0, "greeted": server.greeted}
    finally:
        server.stop()
'''

TIMES = r'''
def said(slow):
    found = timed(slow, 1.0)
    return {"said": found["said"], "under": found["under"]}

for slow in ("silent", "ehlo_after_tls", "quit"):
    for _ in range(3 if slow == "silent" else 4):
        case("channels.mail_timed", SETTINGS, slow, 1.0, ref=lambda slow=slow: said(slow))
'''

GREETING = r'''
def greeted():
    with patch.object(smtplib.socket, "getfqdn", lambda *name: "pc.example.test"):
        return timed("", 20.0)["greeted"]

case("channels.mail_greeting", SETTINGS, ref=greeted)
'''


class CourierMailTimeDiff(advcourier.CourierDiff):
    def test_the_time_in_all_cuts_a_silent_or_trickling_server(self):
        done = self.courier(MAILTIME + TIMES + "\nfinish()\n", label="mailtime", expect_cases=11)
        for result in done["results"]:
            self.assertTrue(result["ok"]["under"], result)

    def test_the_greeting_names_no_pc(self):
        self.courier(MAILTIME + GREETING + "\nfinish()\n", label="mailgreeting")
