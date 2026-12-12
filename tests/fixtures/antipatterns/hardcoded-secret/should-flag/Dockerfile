FROM node:22-alpine
ENV STRIPE_API_KEY=live-payment-secret-1234567890abcdef # expect: hardcoded-secret
ENV DB_PASSWORD=my-prod-postgres-password-12345 # expect: hardcoded-secret
COPY . /app
CMD ["node", "dist/server.js"]
