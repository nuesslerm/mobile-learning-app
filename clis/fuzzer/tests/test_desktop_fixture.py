from http.server import ThreadingHTTPServer
import socket
from threading import Thread
import unittest

from fuzzer.infrastructure.desktop_fixture import DesktopHandler


class FixtureSocket(socket.socket):
    def settimeout(self, value):
        super().settimeout(min(value, 0.02) if value is not None else None)


class FixtureServer(ThreadingHTTPServer):
    def get_request(self):
        accepted, address = super().get_request()
        return FixtureSocket(fileno=accepted.detach()), address


class DesktopFixtureTest(unittest.TestCase):
    def test_given_a_paired_socket_when_the_browser_is_idle_then_the_fixture_keeps_it_open(self):
        with FixtureServer(("127.0.0.1", 0), DesktopHandler) as server:
            worker = Thread(target=server.serve_forever)
            worker.start()
            try:
                with socket.create_connection(server.server_address, timeout=1) as browser:
                    browser.sendall(
                        b"GET /fixture-api/populated/ws?wsTicket=fixture-rpc HTTP/1.1\r\n"
                        b"Host: localhost\r\n"
                        b"Connection: Upgrade\r\n"
                        b"Upgrade: websocket\r\n"
                        b"Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n"
                    )
                    with browser.makefile("rb") as response:
                        self.assertIn(b"101", response.readline())
                        for line in response:
                            if line == b"\r\n":
                                break
                    browser.settimeout(0.25)
                    with self.assertRaises(TimeoutError):
                        browser.recv(1)
            finally:
                server.shutdown()
                worker.join()
