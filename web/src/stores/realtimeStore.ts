import { defineStore } from 'pinia';
import { ref } from 'vue';

export interface SseEventEnvelope {
  event_id: number;
  type: string;
  occurred_at: string;
  payload: Record<string, unknown>;
}

type EventListener = (event: SseEventEnvelope) => void;

const EVENT_TYPES = [
  'order.created',
  'order.payment_marked',
  'order.payment_confirmed',
  'order.in_progress',
  'order.handover_notified',
  'order.completed',
  'order.cancelled',
  'bonus.updated',
  'announcement.published',
];

export const useRealtimeStore = defineStore('realtime', () => {
  const connected = ref(false);
  const lastEventId = ref<number>(0);

  let source: EventSource | null = null;
  let listeners = new Set<EventListener>();

  function dispatch(raw: MessageEvent) {
    try {
      const parsed = JSON.parse(String(raw.data)) as SseEventEnvelope;
      if (typeof parsed.event_id === 'number') {
        lastEventId.value = Math.max(lastEventId.value, parsed.event_id);
      }
      for (const listener of listeners) {
        listener(parsed);
      }
    } catch {
      // ignore malformed event payload
    }
  }

  function connect() {
    if (typeof EventSource === 'undefined') return;
    if (source && source.readyState !== EventSource.CLOSED) return;

    source = new EventSource('/api/v1/events/stream', { withCredentials: true });
    source.onopen = () => {
      connected.value = true;
    };
    source.onerror = () => {
      connected.value = false;
    };
    for (const type of EVENT_TYPES) {
      source.addEventListener(type, dispatch as globalThis.EventListener);
    }
  }

  function disconnect() {
    if (source) {
      source.close();
      source = null;
    }
    connected.value = false;
  }

  function subscribe(fn: EventListener): () => void {
    listeners.add(fn);
    return () => {
      listeners.delete(fn);
    };
  }

  return {
    connected,
    lastEventId,
    connect,
    disconnect,
    subscribe,
  };
});
