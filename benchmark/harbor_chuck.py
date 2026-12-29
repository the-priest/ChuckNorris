"""Chuck in Harbor (https://pypi.org/project/harbor/), and so in the benchmarks that run with it: Terminal-Bench, SWE-bench and others.

    pip install harbor
    export DEEPSEEK_API_KEY=…
    cd benchmark
    harbor run -d <dataset> --agent harbor_chuck:Chuck --model deepseek/deepseek-chat

The model is SERVICE/MODEL, with the services Chuck knows (`chuck setup` lists them); the key is taken from the variable that the
service usually has. Written against Harbor 0.32. It needs Docker.
"""
import json
import os
import shlex

from harbor.agents.installed.base import BaseInstalledAgent, with_prompt_template

INSTALL = "https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh"


class Chuck(BaseInstalledAgent):
    @staticmethod
    def name():
        return "chuck"

    def get_version_command(self):
        return 'export PATH="$HOME/.local/bin:$PATH"; chuck --version'

    def parse_version(self, stdout):
        return stdout.strip().rpartition(" ")[2]

    async def install(self, environment):
        await self.ensure_system_dependencies(environment, ("curl", "git", "bash", "tar", "ca_certificates"))
        # (only what works in a terminal: no voice, no window)
        await self.exec_as_agent(environment, command=f"set -euo pipefail; curl -fsSL {INSTALL} | CHUCK_DEPS=0 CHUCK_VOICE=0 CHUCK_CAMOUFOX=0 sh; export PATH=\"$HOME/.local/bin:$PATH\"; chuck --version")

    def populate_context_post_run(self, context):
        pass

    @with_prompt_template
    async def run(self, instruction, environment, context):
        service, _, model = (self.model_name or "").partition("/")
        if not model:
            raise ValueError("--model SERVICE/MODEL, such as deepseek/deepseek-chat")
        settings = json.dumps({"provider": service, "providers": {service: {"model": model}}, "tts": False, "check_updates": False})
        key = f"{service.upper().replace('-', '_')}_API_KEY"
        env = {key: os.environ[key]} if key in os.environ else {}
        await self.exec_as_agent(environment, env=env, command=(
            f"mkdir -p ~/.config/chucknorris /logs/agent; printf %s {shlex.quote(settings)} > ~/.config/chucknorris/settings.json; "
            f"export PATH=\"$HOME/.local/bin:$PATH\"; chuck run --full {shlex.quote(instruction)} 2>&1 | tee /logs/agent/chuck.txt"))
