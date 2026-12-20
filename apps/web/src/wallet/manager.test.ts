import { describe, it, expect, vi } from 'vitest';
import { WalletManager } from './manager';
import type { WalletAdapter, WalletAdapterEvents } from './adapters';

function createMockAdapter(overrides: Partial<WalletAdapter> = {}): WalletAdapter {
  const listeners = new Set<(event: WalletAdapterEvents) => void>();

  const adapter: WalletAdapter = {
    id: 'mock-wallet',
    name: 'Mock Wallet',
    isInstalled: vi.fn(() => true),
    connect: vi.fn(async () => ({ address: 'GABC1234567890' })),
    restore: vi.fn(async () => ({ address: 'GABC1234567890' })),
    disconnect: vi.fn(async () => undefined),
    subscribe: vi.fn((listener: (event: WalletAdapterEvents) => void) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    }),
    ...overrides,
  };

  return adapter;
}

describe('WalletManager', () => {
  it('surfaces adapter disconnect errors and keeps connected state', async () => {
    const disconnectError = new Error('adapter disconnect failed');
    const adapter = createMockAdapter({
      disconnect: vi.fn(async () => {
        throw disconnectError;
      }),
    });

    const manager = new WalletManager([adapter]);

    await manager.connect('mock-wallet');

    const connectedState = manager.getState();
    expect(connectedState.status).toBe('connected');
    expect(connectedState.address).toBe('GABC1234567890');
    expect(connectedState.walletId).toBe('mock-wallet');

    await expect(manager.disconnect()).rejects.toThrow('adapter disconnect failed');

    const stateAfterFailure = manager.getState();
    expect(stateAfterFailure.status).toBe('connected');
    expect(stateAfterFailure.address).toBe('GABC1234567890');
    expect(stateAfterFailure.walletId).toBe('mock-wallet');
  });

  it('resets state to disconnected when adapter disconnect succeeds', async () => {
    const adapter = createMockAdapter();

    const manager = new WalletManager([adapter]);

    await manager.connect('mock-wallet');
    expect(manager.getState().status).toBe('connected');

    await manager.disconnect();

    const state = manager.getState();
    expect(state.status).toBe('disconnected');
    expect(state.address).toBeUndefined();
    expect(state.walletId).toBeUndefined();
  });
});