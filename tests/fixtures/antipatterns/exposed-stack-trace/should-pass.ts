export function errorHandler(err: Error, req: any, res: any, logger: any) {
  logger.error({ err, requestId: req.id }, 'unhandled request error');
  return res.status(500).json({
    type: 'https://errors.example.com/internal',
    title: 'Internal Server Error',
    status: 500,
    detail: 'An unexpected error occurred.',
    instance: req.id,
  });
}
