<script lang="ts">
    import {FsmSocket} from "$lib/socket.svelte.js";
    import {WsReadyState} from "$lib/types/ws-ready-state.js";

    // Direct h2 WS to the backend origin. The browser negotiates HTTP/2 via ALPN
    // and upgrades through Extended CONNECT (RFC 8441) — no reverse proxy in between.
    const socket = new FsmSocket('wss://localhost:3000/api/ws');

    $effect(() => {
        if (socket.status === WsReadyState.open) {
            socket.send({type: "Log", payload: {message: "Hello World"}});
        }
    })

    $effect(() => {
        return () => socket.close();
    })

    const disabled = $derived(socket.status !== WsReadyState.open)

    let message = $state("Hello World");
    async function sendMessage(event: SubmitEvent): Promise<void> {
        event.preventDefault();
        socket.send({type: "Log", payload: {message}});
        message = "";
    }
</script>

<p>Status: {socket.status}</p>

<ul>
    {#each socket.messages as msg (msg.correlation_id)}
        <li>{JSON.stringify(msg)}</li>
    {/each}
</ul>

<form onsubmit={sendMessage}>
    <label for="message">Message:</label>
    <input id="message" type="text" bind:value={message} required />
    <button type="submit" {disabled}>Send</button>
</form>
