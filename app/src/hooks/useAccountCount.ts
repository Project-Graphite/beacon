import { useSyncExternalStore } from 'react';
import { accountsStatus } from '../beacon';

const listeners = new Set<() => void>();
let count = 0;
let requested = false;

export function setAccountCount(next: number) {
  if (next === count) return;
  count = next;
  listeners.forEach((listener) => listener());
}

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  if (!requested) {
    requested = true;
    void accountsStatus().then((accounts) => setAccountCount(accounts.length));
  }
  return () => void listeners.delete(listener);
};

const read = () => count;

export const useAccountCount = () => useSyncExternalStore(subscribe, read);
