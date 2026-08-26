import { WsReadyState } from '$lib/types/index.js';
import type { WsEnvelope, WsMessage, Command, Entry, OperationView } from '$lib/types/index.js';
import { applyEntries } from '$lib/entries-cache.js';

const MAX_OPERATIONS = 50;
const INITIAL_DELAY_MS = 1_000;
const MAX_DELAY_MS = 30_000;

export class FsmSocket {
	status = $state<WsReadyState>(WsReadyState.connecting);
	// One entry list per directory, keyed by root-relative path ("" = root).
	entries = $state<Record<string, Entry[]>>({});
	operations = $state<OperationView[]>([]);
	logs = $state<string[]>([]);
	messages = $state<WsEnvelope[]>([]);

	#url: string;
	#socket!: WebSocket;
	#retryDelay = INITIAL_DELAY_MS;
	#retryTimer: ReturnType<typeof setTimeout> | null = null;
	#intentionalClose = false;

	constructor(url: string) {
		this.#url = url;
		this.#connect();
		window.addEventListener('online', this.#onOnline);
	}

	#connect(): void {
		this.#socket = new WebSocket(this.#url);

		this.#socket.onopen = () => {
			this.status = WsReadyState.open;
			this.#retryDelay = INITIAL_DELAY_MS;
		};

		this.#socket.onclose = () => {
			if (this.#intentionalClose) return;
			this.status = WsReadyState.reconnecting;
			this.#scheduleReconnect();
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

	#scheduleReconnect(): void {
		this.#retryTimer = setTimeout(() => {
			this.#retryTimer = null;
			this.#connect();
		}, this.#retryDelay);
		this.#retryDelay = Math.min(this.#retryDelay * 2, MAX_DELAY_MS);
	}

	// Arrow field so addEventListener and removeEventListener see the same reference.
	#onOnline = (): void => {
		if (this.#intentionalClose || this.status === WsReadyState.open) return;
		if (this.#retryTimer !== null) {
			clearTimeout(this.#retryTimer);
			this.#retryTimer = null;
		}
		this.#connect();
	};

	#apply(envelope: WsEnvelope): void {
		switch (envelope.type) {
			case 'Operation':
				this.#applyOperation(envelope.payload);
				break;
			case 'Entries':
				this.entries = applyEntries(this.entries, envelope.payload);
				break;
			case 'Log':
				this.logs = [...this.logs, envelope.payload.message];
				break;
			default:
				break;
		}
	}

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

	// Every command's args[0] is a root-relative path ("" = the watched root).
	#command(command: Command, path: string): string {
		return this.send({ type: 'Command', payload: { command, args: [path] } });
	}

	list(path = ''): string {
		return this.#command('list', path);
	}

	mkdir(path: string): string {
		return this.#command('mkdir', path);
	}

	rmdir(path: string): string {
		return this.#command('rmdir', path);
	}

	touch(path: string): string {
		return this.#command('touch', path);
	}

	rm(path: string): string {
		return this.#command('rm', path);
	}

	close(): void {
		this.#intentionalClose = true;
		window.removeEventListener('online', this.#onOnline);
		if (this.#retryTimer !== null) {
			clearTimeout(this.#retryTimer);
			this.#retryTimer = null;
		}
		this.#socket.close();
	}
}

export const fsmSocket = new FsmSocket('wss://localhost:3000/api/ws');
