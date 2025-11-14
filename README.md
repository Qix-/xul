# Grok Unleashed (XUL)

**XUL** (Xai/grok UnLeashed) is my spin on agentic AI systems. It's designed as an incredibly stupid, flexible
agentic system that can be easily extended with new tools and capabilities.

It's meant to be run in a sandboxed environment where you can give it a bunch of tools to play with and see
what it does. The basic premise is that it will be seeded with one or more prompts and a set of tools it
can leverage to carry out the tasks it is given. It will then run as long as absolutely necessary to
complete the task.

See the following pseudo-code:

```
initial_prompts = [...]
SEND(initial_prompts)
LOOP:
    response = RECEIVE()
    IF response contains tool calls:
        FOR each tool call in response:
            result = EXECUTE_TOOL_CALL(tool call)
            SEND(result)
    ELSE:
        BREAK LOOP
```

# License
Copyright &copy; 2025 Josh Junon. Released under the MIT license.