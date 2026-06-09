import { WsReadyState } from '$lib/types/ws-ready-state.js';
import type { WsEnvelope } from '$lib/types/ws-envelope.js';
import type { WsMessage } from '$lib/types/ws-message.js';

export class FsmSocket {
	messages = $state<WsEnvelope[]>([]);
	status = $state<WsReadyState>(WsReadyState.connecting);

	#socket: WebSocket;

	constructor(url: string) {
		this.#socket = new WebSocket(url);

		this.#socket.onopen = () => {
			console.log('Connection opened');
			this.status = WsReadyState.open;
		};
		this.#socket.onclose = () => {
			console.log('Connection closed');
			this.status = WsReadyState.closed;
		};
		this.#socket.onmessage = (event) => {
			console.log('Received message', event.data);
			try {
				const msg: WsEnvelope = JSON.parse(event.data);
				this.messages = [...this.messages, msg];
			} catch (err) {
				console.error('Failed to parse message', err);
			}
		};
		this.#socket.onerror = (error) => {
			console.error(error);
		};
	}

	send(msg: WsMessage) {
		const envelope: WsEnvelope = {
			correlation_id: crypto.randomUUID(),
			...msg
		};

		if (this.#socket.readyState == WebSocket.OPEN) {
			this.#socket.send(JSON.stringify(envelope));
		}
	}

	close() {
		this.#socket.close();
	}
}
