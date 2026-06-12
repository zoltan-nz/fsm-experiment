import { WsReadyState } from '$lib/types/ws-ready-state.js';
import type { WsEnvelope } from '$lib/types/ws-envelope.js';
import type { WsMessage } from '$lib/types/ws-message.js';
import type { TaskState } from '$lib/types/task-state.js';

export interface ReceivedEnvelope {
	seq: number;
	envelope: WsEnvelope;
}

export class FsmSocket {
	messages = $state<ReceivedEnvelope[]>([]);
	status = $state<WsReadyState>(WsReadyState.connecting);
	taskState = $state<TaskState>('Pending');
	logs = $state<string[]>([]);

	#socket: WebSocket;
	#seq = 0;

	constructor(url: string) {
		this.#socket = new WebSocket(url);

		this.#socket.onopen = () => {
			this.status = WsReadyState.open;
		};
		this.#socket.onclose = () => {
			this.status = WsReadyState.closed;
		};
		this.#socket.onmessage = (event) => {
			try {
				const envelope: WsEnvelope = JSON.parse(event.data);
				this.messages = [...this.messages, { seq: this.#seq++, envelope }];
				this.#apply(envelope);
			} catch (err) {
				console.error('Failed to parse message', err);
			}
		};
		this.#socket.onerror = (error) => {
			console.error(error);
		};
	}

	#apply(envelope: WsEnvelope): void {
		switch (envelope.type) {
			case 'State':
				this.taskState = envelope.payload;
				break;
			case 'Log':
				this.logs = [...this.logs, envelope.payload.message];
				break;
			default:
				// Ping keeps the connection warm; nothing to render.
				break;
		}
	}

	send(msg: WsMessage): string {
		const envelope: WsEnvelope = {
			correlation_id: crypto.randomUUID(),
			...msg
		};

		if (this.#socket.readyState === WebSocket.OPEN) {
			this.#socket.send(JSON.stringify(envelope));
		}
		return envelope.correlation_id;
	}

	close() {
		this.#socket.close();
	}
}
