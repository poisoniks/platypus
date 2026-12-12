import express from 'express';

const router = express.Router();

function toUserDto(user: { id: string; email: string; displayName: string }) {
  return { id: user.id, email: user.email, displayName: user.displayName };
}

router.get('/users/:id', async (req, res) => {
  const user = await prisma.user.findUnique({
    where: { id: req.params.id },
    select: { id: true, email: true, displayName: true },
  });
  return res.json(user);
});

router.get('/accounts/:id', async (req, res) => {
  const account = await AccountModel.findById(req.params.id);
  return res.json(toUserDto(account));
});
