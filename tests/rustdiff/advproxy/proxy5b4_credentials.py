"""The forwarders of seat proxy5b4: where a capability's secret goes, car-adv's and car-platform's through advserve's
`p5b4` call (examples/advserve/ops_proxy5b4.rs), each with the reference's signature.

    credentials   Secrets, WindowsCredentials      (car_adv::credentials, car_platform::credman)

`Secrets(registry, backend)` is car-adv's over the test's registry (its definitions, as the runtime's forwarder hands
them) and its backend, asked by target here (`backend.read/write/delete`); what the backend raised is raised again as
it came. `WindowsCredentials(library)` is car-platform's `credman` rules (`Through`, the seam the product never makes)
over the test's stand-in for advapi32: each of CredWriteW, CredReadW, CredFree and CredDeleteW is asked here and called
on the stand-in as the reference calls it - a `_CREDENTIAL` built from what car-platform hands, `ctypes.byref`, the
error `ctypes.get_last_error()` says. One handed no library touches no Credential Manager: each call fails (the
reference's would load this PC's advapi32). `SecretError` and the ctypes structures are the reference's (handed, data).
"""
from __future__ import annotations

import importlib

from .pipe import PIPE, plain

_PACKAGE = "codex_auto_resume_advanced."


def _module(name="credentials"):
    return importlib.import_module(_PACKAGE + name)


def _secret_error(reply):
    return _module().SecretError(reply.get("message") or "secret")


class Secrets:
    """car-adv's `Secrets`, its registry the test's and its backend asked by target."""

    def __init__(self, registry, backend=None):
        self.registry = registry
        self._backend = backend
        self._kept = None
        self._number = PIPE.session(self)

    @property
    def backend(self):
        if self._backend is None:
            self._backend = _module().WindowsCredentials()
        return self._backend

    def _call(self, method, capability, name, *more):
        from .runtime import definitions
        self._kept = None
        try:
            return PIPE.request(self._number, "p5b4", method=method, asker=self._number,
                                definitions=definitions(self.registry),
                                capability=capability if isinstance(capability, str) else None,
                                name=plain(name), args=[plain(each) for each in more])
        except _module().SecretError:
            if self._kept is not None:
                raise self._kept from None
            raise

    def target(self, capability, name) -> str:
        return self._call("secrets.target", capability, name)

    def read(self, capability, name):
        return self._call("secrets.read", capability, name)

    def write(self, capability, name, secret) -> None:
        self._call("secrets.write", capability, name, secret if isinstance(secret, str) else None)

    def delete(self, capability, name) -> bool:
        return self._call("secrets.delete", capability, name)

    # ------------------------------------------------------------ what car-adv asks back: the backend, by target
    def answer(self, line):
        name, target = line["name"], line["target"]
        try:
            if name == "backend.read":
                found = self.backend.read(target)
                return found if isinstance(found, str) else None
            if name == "backend.write":
                self.backend.write(target, line["secret"])
                return None
            if name == "backend.delete":
                return bool(self.backend.delete(target))
        except BaseException as error:     # noqa: BLE001 - raised out of the call again, as the reference lets it out
            self._kept = error
            raise
        raise KeyError(name)

    def raised(self, reply):
        if reply.get("raised") == "SecretError":
            return _secret_error(reply)
        return RuntimeError(reply.get("raised"))


class WindowsCredentials:
    """car-platform's `credman` rules over the test's advapi32 (`library`), each call asked here."""

    def __init__(self, library=None):
        self._library = library
        self._found = {}
        self._kept = None
        self._number = PIPE.session(self)

    def _call(self, method, target, *more):
        self._kept = None
        try:
            return PIPE.request(self._number, "p5b4", method=method, asker=self._number,
                                target=target if isinstance(target, str) else "", args=list(more))
        except _module().SecretError:
            if self._kept is not None:
                raise self._kept from None
            raise

    def read(self, target):
        return self._call("credman.read", target)

    def write(self, target, secret) -> None:
        if not isinstance(secret, str):
            secret.encode("utf-8")              # the reference's first use of it: what it raises, raised here
        self._call("credman.write", target, secret)

    def delete(self, target) -> bool:
        return self._call("credman.delete", target)

    # ------------------------------------------------------------ what car-platform asks back: advapi32's calls
    def answer(self, line):
        import ctypes
        credentials = _module()
        library = self._library
        name = line["name"]
        try:
            if library is None:
                raise OSError("advproxy loads no advapi32: no real Credential Manager is touched")
            if name == "cred.write":
                data = bytes(line["blob"])
                blob = (ctypes.c_ubyte * len(data)).from_buffer_copy(data)
                credential = credentials._CREDENTIAL(
                    Flags=line["flags"], Type=line["kind"], TargetName=line["target"], CredentialBlobSize=len(data),
                    CredentialBlob=ctypes.cast(blob, ctypes.POINTER(ctypes.c_ubyte)), Persist=line["persist"],
                    UserName=line["user"])
                if library.CredWriteW(ctypes.byref(credential), line["call_flags"]):
                    return {"ok": True}
                return {"error": ctypes.get_last_error()}
            if name == "cred.read":
                found = ctypes.POINTER(credentials._CREDENTIAL)()
                if not library.CredReadW(line["target"], line["kind"], line["flags"], ctypes.byref(found)):
                    return {"error": ctypes.get_last_error()}
                credential = found.contents
                blob = ctypes.string_at(credential.CredentialBlob, credential.CredentialBlobSize)
                number = len(self._found) + 1
                while number in self._found:
                    number += 1
                self._found[number] = found
                return {"blob": list(blob), "handle": number}
            if name == "cred.free":
                library.CredFree(self._found.pop(line["handle"]))
                return None
            if name == "cred.delete":
                if library.CredDeleteW(line["target"], line["kind"], line["flags"]):
                    return {"ok": True}
                return {"error": ctypes.get_last_error()}
        except OSError:
            raise
        except BaseException as error:     # noqa: BLE001 - the stand-in's raise, out of the call again as it came
            self._kept = error
            raise
        raise KeyError(name)

    def raised(self, reply):
        if reply.get("raised") == "SecretError":
            return _secret_error(reply)
        return RuntimeError(reply.get("raised"))
