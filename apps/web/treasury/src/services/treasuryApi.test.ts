import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import axios from 'axios';
import { treasuryApi } from './treasuryApi';

vi.mock('axios');

const mockedAxios = axios as unknown as {
  request: ReturnType<typeof vi.fn>;
  isAxiosError: (err: unknown) => boolean;
};

describe('treasuryApi retry policy', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    mockedAxios.request = vi.fn();
    mockedAxios.isAxiosError = (err: unknown): boolean =>
      typeof err === 'object' && err !== null && (err as { isAxiosError?: boolean }).isAxiosError === true;
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it('rejects immediately on a 404 response without retrying', async () => {
    const error = {
      isAxiosError: true,
      response: {
        status: 404,
        data: { message: 'Not found' },
      },
      message: 'Request failed with status code 404',
    };
    mockedAxios.request.mockRejectedValue(error);

    const promise = treasuryApi.get('/treasury/does-not-exist');
    const assertion = expect(promise).rejects.toMatchObject({
      response: { status: 404, data: { message: 'Not found' } },
      message: 'Request failed with status code 404',
    });

    await vi.runAllTimersAsync();
    await assertion;

    expect(mockedAxios.request).toHaveBeenCalledTimes(1);
  });

  it('retries a 503 response the configured number of times before rejecting', async () => {
    const error = {
      isAxiosError: true,
      response: {
        status: 503,
        data: { message: 'Service unavailable' },
      },
      message: 'Request failed with status code 503',
    };
    mockedAxios.request.mockRejectedValue(error);

    const promise = treasuryApi.get('/treasury/unavailable');
    const assertion = expect(promise).rejects.toMatchObject({
      response: { status: 503, data: { message: 'Service unavailable' } },
      message: 'Request failed with status code 503',
    });

    await vi.runAllTimersAsync();
    await assertion;

    expect(mockedAxios.request.mock.calls.length).toBeGreaterThan(1);
  });

  it('retries network errors and rejects with the original error shape', async () => {
    const error = {
      isAxiosError: true,
      message: 'Network Error',
    };
    mockedAxios.request.mockRejectedValue(error);

    const promise = treasuryApi.get('/treasury/network');
    const assertion = expect(promise).rejects.toMatchObject({
      message: 'Network Error',
    });

    await vi.runAllTimersAsync();
    await assertion;

    expect(mockedAxios.request.mock.calls.length).toBeGreaterThan(1);
  });
});