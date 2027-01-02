"""One failing test, in the lane's own way, and then what the holder and the file say."""
import os, subprocess, sys
print("TEMP", os.environ.get("TEMP"), "MSYSTEM", os.environ.get("MSYSTEM"), flush=True)
sys.path[:0] = ["scripts/build"]
import ref26
env = dict(os.environ, PYTHONPATH=os.pathsep.join([*map(str, ref26.roots(False)), "src", "tests", "."]))
names = ["test_bughunt_install.FirstInstallHalfCopied.test_a_failed_first_copy_leaves_no_half_program_and_does_not_say_one_was_put_back",
         "test_bughunt_install.UpdatePutBack.test_an_installation_put_back_whole_is_a_finished_one"]
sys.exit(subprocess.run([sys.executable, "-m", "unittest", "-v", *names], env=env).returncode)
