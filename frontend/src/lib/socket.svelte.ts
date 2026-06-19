import { WsReadyState } from '$lib/types/ws-ready-state.js';
import type { WsEnvelope } from '$lib/types/ws-envelope.js';
import type { WsMessage } from '$lib/types/ws-message.js';
import type { Command } from '$lib/types/command.js';
import type { OperationView } from '$lib/types/operation-view.js';

/** Keep the operation history bounded so a long session can't grow unbounded. */
const MAX_OPERATIONS = 50;

export class FsmSocket {
	status = $state<WsReadyState>(WsReadyState.connecting);
	/** Subdirectories of the watched folder, kept in sync via Folders messages. */
	folders = $state<string[]>([]);
	/** Tracked operations, most recent first; updated in place as their FSM moves. */
	operations = $state<OperationView[]>([]);
	logs = $state<string[]>([]);
	/** Raw envelopes for the debug panel. */
	messages = $state<WsEnvelope[]>([]);

	#socket: WebSocket;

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
				this.messages = [...this.messages, envelope];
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
			case 'Operation':
				this.#applyOperation(envelope.payload);
				break;
			case 'Folders':
				this.folders = envelope.payload.folders;
				break;
			case 'Log':
				this.logs = [...this.logs, envelope.payload.message];
				break;
			default:
				break;
		}
	}

	/** Upsert an operation by id: replace the matching row, or prepend a new one. */
	#applyOperation(op: OperationView): void {
		const index = this.operations.findIndex((o) => o.id === op.id);
		if (index === -1) {
			this.operations = [op, ...this.operations].slice(0, MAX_OPERATIONS);
		} else {
			const next = [...this.operations];
			next[index] = op;
			this.operations = next;
		}
	}

	send(msg: WsMessage): string {
		const envelope: WsEnvelope = {
			unix_timestamp_us: Number(BigInt(Date.now()) * 1000n),
			correlation_id: crypto.randomUUID(),
			...msg
		};

		if (this.#socket.readyState === WebSocket.OPEN) {
			this.#socket.send(JSON.stringify(envelope));
		}
		return envelope.correlation_id;
	}

	#command(command: Command, args: string[]): string {
		return this.send({ type: 'Command', payload: { command, args } });
	}

	mkdir(name: string): string {
		return this.#command('mkdir', [name]);
	}

	rmdir(name: string): string {
		return this.#command('rmdir', [name]);
	}

	list(): string {
		return this.#command('list', []);
	}

	close(): void {
		this.#socket.close();
	}
}
