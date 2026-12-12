import express from 'express';

const router = express.Router();

router.get('/users/:id', async (req, res) => {
  const user = await prisma.user.findUnique({ where: { id: req.params.id } }); // expect: orm-entity-direct-return
  return res.json(user);
});

router.get('/accounts/:id', async (req, res) => {
  return res.json(await AccountModel.findById(req.params.id)); // expect: orm-entity-direct-return
});
