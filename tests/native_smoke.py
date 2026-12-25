"""End-to-end native HTTP check. Requires built Riff, GCC and Python 3."""
import pathlib
import socket
import subprocess
import tempfile
import time
import urllib.request

root = pathlib.Path(__file__).resolve().parents[1]
compiler = root / "target" / "release" / ("riff.exe" if __import__("os").name == "nt" else "riff")
with socket.socket() as reservation:
    reservation.bind(("127.0.0.1", 0))
    port = reservation.getsockname()[1]
with tempfile.TemporaryDirectory() as directory:
    project = pathlib.Path(directory)
    (project / "main.riff").write_text(f'task main {{ serve({port}, "Riff HTTP works") }}')
    subprocess.run([str(compiler), "build", "main.riff"], cwd=project, check=True, timeout=30)
    executable = project / ".riff" / "build" / ("program.exe" if __import__("os").name == "nt" else "program")
    server = subprocess.Popen([str(executable)], cwd=project, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    try:
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        last_error = None
        for _ in range(10):
            try:
                response = opener.open(f"http://127.0.0.1:{port}/", timeout=2)
                assert response.read() == b"Riff HTTP works"
                print("Native HTTP check passed")
                break
            except OSError as error:
                last_error = error
                if server.poll() is not None:
                    raise RuntimeError(server.stderr.read().decode())
                time.sleep(0.2)
        else:
            raise last_error
    finally:
        server.terminate()
        server.communicate(timeout=5)
