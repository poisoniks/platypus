export const stripeKey = process.env.STRIPE_SECRET_KEY ?? "";

export const githubToken = process.env.GITHUB_TOKEN;

// Placeholder / documentation examples should not flag
const exampleApiKey = "your_api_key_here";
const testSecretPlaceholder = "changeme";
const envTemplateRef = "${JWT_SECRET}";
const publicKeyLabel = "stripe_publishable_key";

// Public identifier / non-secret config
const awsRegion = "us-east-1";
const tokenType = "Bearer";

// platypus-disable-next-line hardcoded-secret: intentional unit-test fixture value
const waivedSecret = "intentional-waived-signing-secret-9988";
