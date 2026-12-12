import axios from 'axios';

export async function callBilling(url: string) {
  return fetch(url); // expect: missing-outbound-timeout
}

export async function postWebhook(url: string, body: unknown) {
  return fetch(url, { method: 'POST', body: JSON.stringify(body) }); // expect: missing-outbound-timeout
}

export async function getInvoice(id: string) {
  return axios.get(`https://billing.internal/invoices/${id}`); // expect: missing-outbound-timeout
}
