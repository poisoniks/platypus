import axios from 'axios';

const billingClient = axios.create({
  baseURL: 'https://billing.internal',
  timeout: 4000,
});

export async function callBilling(url: string) {
  return fetch(url, { signal: AbortSignal.timeout(5000) });
}

export async function postWebhook(url: string, body: unknown) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), 3000);
  try {
    return await fetch(url, { method: 'POST', body: JSON.stringify(body), signal: controller.signal });
  } finally {
    clearTimeout(timer);
  }
}

export async function getInvoice(id: string) {
  return axios.get(`https://billing.internal/invoices/${id}`, { timeout: 2500 });
}

export async function getClientInvoice(id: string) {
  return billingClient.get(`/invoices/${id}`);
}
